"""Observe/drive a Java Swing window through the public Java Access Bridge API.

Usage: python jab.py <pid> cmd [args] [-- cmd args]...
  wins                      list visible top-level windows of the process
  use <title-substr|#hwnd>  select window (default: largest)
  tree [maxdepth]           print accessible tree (showing nodes only)
  do <name> [role] [n]      run the default accessible action on nth match
  click <name> [role] [n]   post a mouse click at centre of the match
  rclick / dclick           same, right button / double click
  at <x> <y> [r|d]          click at physical screen pixels
  set <text> [role] [n]     set text contents of nth role (default text)
  key <vk-hex> [mod-hex..]  press a key (only if target is foreground)
  front / scr <path>        bring to front / save screen region with popups
  type <ascii>              type text
  raw                       unfiltered tree
  shot <path>               save PNG of the window (PrintWindow)
  wait <seconds> / settle [max]  sleep / poll until the screen is stable
"""
import sys, time, ctypes as C, os
from ctypes import wintypes as W
import win32gui, win32ui, win32process, win32con, win32api
from PIL import Image
C.windll.shcore.SetProcessDpiAwareness(2)
JRE = os.environ.get("JAB_JRE", r"C:\Program Files\FileBot\jre\bin")
os.add_dll_directory(JRE)
jab = C.CDLL(os.path.join(JRE, "windowsaccessbridge-64.dll"))
J = C.c_int64
class Info(C.Structure):
    _fields_ = [("name", C.c_wchar*1024), ("desc", C.c_wchar*1024), ("role", C.c_wchar*256), ("role_en", C.c_wchar*256),
      ("states", C.c_wchar*256), ("states_en", C.c_wchar*256), ("index", C.c_int), ("n", C.c_int), ("x", C.c_int), ("y", C.c_int),
      ("w", C.c_int), ("h", C.c_int), ("comp", C.c_int), ("act", C.c_int), ("sel", C.c_int), ("text", C.c_int), ("ifs", C.c_int)]
class ActInfo(C.Structure): _fields_ = [("name", C.c_wchar*256)]
class Acts(C.Structure): _fields_ = [("count", C.c_int), ("a", ActInfo*256)]
class ToDo(C.Structure): _fields_ = [("count", C.c_int), ("a", ActInfo*32)]
class TInfo(C.Structure): _fields_ = [("charCount", C.c_int), ("caret", C.c_int), ("idx", C.c_int)]
jab.getAccessibleContextFromHWND.argtypes = [W.HWND, C.POINTER(C.c_long), C.POINTER(J)]
jab.getAccessibleContextInfo.argtypes = [C.c_long, J, C.POINTER(Info)]
jab.getAccessibleChildFromContext.argtypes = [C.c_long, J, C.c_int]; jab.getAccessibleChildFromContext.restype = J
jab.getAccessibleActions.argtypes = [C.c_long, J, C.POINTER(Acts)]
jab.doAccessibleActions.argtypes = [C.c_long, J, C.POINTER(ToDo), C.POINTER(C.c_int)]
jab.setTextContents.argtypes = [C.c_long, J, C.c_wchar_p]
jab.getAccessibleTextInfo.argtypes = [C.c_long, J, C.POINTER(TInfo), C.c_int, C.c_int]
jab.getAccessibleTextRange.argtypes = [C.c_long, J, C.c_int, C.c_int, C.c_wchar_p, C.c_short]
jab.Windows_run()
def pump(sec=0.3):
    t = time.time()+sec
    while time.time() < t: win32gui.PumpWaitingMessages(); time.sleep(.01)
if {'tree','raw','do','click','rclick','dclick','set'} & set(sys.argv): pump(.8)
pid = int(sys.argv[1])
def wins():
    r = []
    def cb(h, _):
        if win32gui.IsWindowVisible(h) and win32process.GetWindowThreadProcessId(h)[1] == pid:
            x, y, a, b = win32gui.GetWindowRect(h)
            if a-x > 5: r.append((h, win32gui.GetClassName(h), win32gui.GetWindowText(h), (x, y, a-x, b-y)))
    win32gui.EnumWindows(cb, None); return r
cur = None
def hw():
    global cur
    if cur is None or not win32gui.IsWindow(cur): cur = max(wins(), key=lambda w: w[3][2]*w[3][3])[0]
    return cur
def nodes():
    vm, ac = C.c_long(), J()
    if not jab.getAccessibleContextFromHWND(hw(), vm, ac): raise SystemExit("not a java window / bridge inactive")
    def rec(a, d):
        i = Info()
        if not jab.getAccessibleContextInfo(vm.value, a, i): return
        if i.role_en in ("popup menu","menu") and "showing" not in i.states_en: return
        if "showing" in i.states_en or not d: yield d, a, i
        for k in range(min(i.n, 400)):
            c = jab.getAccessibleChildFromContext(vm.value, a, k)
            if c: yield from rec(c, d+1)
    return vm.value, rec(ac.value, 0)
def txt(vm, a):
    t = TInfo()
    if jab.getAccessibleTextInfo(vm, a, t, 0, 0) and 0 < t.charCount < 4000:
        n = min(t.charCount, 900); b = C.create_unicode_buffer(n+2)
        if jab.getAccessibleTextRange(vm, a, 0, n-1, b, n+1): return b.value
    return ""
def find(name, role=None, n=0):
    vm, it = nodes(); part = []
    for d, a, i in it:
        if role and i.role_en != role: continue
        if i.name == name or i.desc == name:
            if n == 0: return vm, a, i
            n -= 1
        elif name and name.lower() in (i.name+" "+i.desc).lower(): part.append((vm, a, i))
    if part: return part[min(n, len(part)-1)]
    raise SystemExit(f"not found: {name} {role}")
def mouse(h, X, Y, kind=""):
    """Real mouse input: Swing buttons only arm when the cursor is really over them."""
    root = win32gui.WindowFromPoint((X, Y)); owner = win32process.GetWindowThreadProcessId(root)[1]
    if owner != pid: raise SystemExit(f"refusing click at {X},{Y}: window belongs to pid {owner}")
    old = win32api.GetCursorPos(); win32api.SetCursorPos((X, Y)); pump(.12)
    dn, up = (8, 16) if kind == "r" else (2, 4)
    for _ in range(2 if kind == "d" else 1):
        win32api.mouse_event(dn, 0, 0); pump(.05); win32api.mouse_event(up, 0, 0); pump(.05)
    if not os.environ.get("JAB_STAY"): pump(.1); win32api.SetCursorPos(old)
def shot(path):
    h = hw(); x, y, a, b = win32gui.GetWindowRect(h); w, hh = a-x, b-y
    dc = win32gui.GetWindowDC(h); m = win32ui.CreateDCFromHandle(dc); s = m.CreateCompatibleDC(); bm = win32ui.CreateBitmap()
    bm.CreateCompatibleBitmap(m, w, hh); s.SelectObject(bm); C.windll.user32.PrintWindow(h, s.GetSafeHdc(), 2)
    im = Image.frombuffer("RGB", (w, hh), bm.GetBitmapBits(True), "raw", "BGRX", 0, 1)
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True); im.save(path); print("saved", path, im.size)
def run(c, a):
    global cur
    if c == "wins":
        for w in wins(): print(w)
    elif c == "use":
        cur = int(a[0][1:]) if a[0][0] == "#" else next((w[0] for w in wins() if a[0].lower() in w[2].lower()), None)
        if cur is None: raise SystemExit("no window "+a[0])
    elif c == "tree":
        vm, it = nodes(); mx = int(a[0]) if a else 99
        skip = {"panel", "layered pane", "root pane", "viewport", "filler", "separator", "scroll bar", "split pane"}
        for d, x, i in it:
            if d > mx or (not os.environ.get("JAB_ALL") and i.role_en in skip and not i.name): continue
            t = txt(vm, x) if i.text else ""; st = [s for s in i.states_en.split(",") if s in ("selected", "checked", "expanded", "editable")]
            if i.name or i.desc or t or i.role_en not in ("label",):
                print(" "*d+f"[{i.role_en}] {i.name!r}"+(f" desc={i.desc!r}" if i.desc else "")+(f" text={t!r}" if t and t != i.name else "")+(f" {st}" if st else "")+f" @{i.x},{i.y} {i.w}x{i.h}")
    elif c == "do":
        vm, x, i = find(a[0], a[1] if len(a) > 1 and a[1] != "-" else None, int(a[2]) if len(a) > 2 else 0)
        ac = Acts(); jab.getAccessibleActions(vm, x, ac)
        if not ac.count: print("no action; clicking"); return mouse(hw(), *phys(i))
        t = ToDo(); t.count = 1; t.a[0].name = ac.a[0].name; f = C.c_int(); print("do", i.role_en, i.name, ac.a[0].name)
        jab.doAccessibleActions(vm, x, t, f)
    elif c in ("click", "rclick", "dclick"):
        vm, x, i = find(a[0], a[1] if len(a) > 1 and a[1] != "-" else None, int(a[2]) if len(a) > 2 else 0)
        mouse(hw(), *phys(i), {"click": "", "rclick": "r", "dclick": "d"}[c]); print(c, i.role_en, i.name)
    elif c == "at":
        mouse(hw(), int(a[0]), int(a[1]), a[2] if len(a) > 2 else "")
    elif c == "set":
        role = a[1] if len(a) > 1 else "text"; n = int(a[2]) if len(a) > 2 else 0; vm, it = nodes()
        for d, x, i in it:
            if i.role_en == role and "editable" in i.states_en:
                if n == 0: return print("set", jab.setTextContents(vm, x, a[0]))
                n -= 1
        raise SystemExit("no text field")
    elif c == "key":
        v = int(a[0], 16); 
        if win32process.GetWindowThreadProcessId(win32gui.GetForegroundWindow())[1] != pid: raise SystemExit("target not foreground")
        mods = [int(m, 16) for m in a[1:]]
        for m in mods: win32api.keybd_event(m, 0, 0, 0)
        win32api.keybd_event(v, 0, 0, 0); pump(.03); win32api.keybd_event(v, 0, 2, 0)
        for m in mods: win32api.keybd_event(m, 0, 2, 0)
    elif c == "shot": shot(a[0])
    elif c == "raw":
        vm, ac = C.c_long(), J(); jab.getAccessibleContextFromHWND(hw(), vm, ac)
        def r(a, d):
            i = Info(); ok = jab.getAccessibleContextInfo(vm.value, a, i); print(" "*d, ok, i.role_en, repr(i.name), i.states_en, i.n)
            for k in range(min(i.n, 60)): r(jab.getAccessibleChildFromContext(vm.value, a, k), d+1)
        r(ac.value, 0)
    elif c == "front":
        win32api.keybd_event(0x12, 0, 0, 0); win32gui.SetForegroundWindow(hw()); win32api.keybd_event(0x12, 0, 2, 0); pump(.4)
        print("foreground:", win32gui.GetForegroundWindow() == hw())
    elif c == "scr":  # screen region covering the main window: includes popups
        from PIL import ImageGrab
        h = max(wins(), key=lambda w: w[3][2]*w[3][3]); x, y, w, hh = h[3]
        os.makedirs(os.path.dirname(a[0]) or ".", exist_ok=True)
        ImageGrab.grab((max(x,0), max(y,0), x+w, y+hh)).save(a[0]); print("saved", a[0])
    elif c == "type":
        if win32process.GetWindowThreadProcessId(win32gui.GetForegroundWindow())[1] != pid: raise SystemExit("target not foreground")
        for ch in a[0]:
            v = win32api.VkKeyScan(ch); sh = v >> 8 & 1
            if sh: win32api.keybd_event(16, 0, 0, 0)
            win32api.keybd_event(v & 255, 0, 0, 0); win32api.keybd_event(v & 255, 0, 2, 0)
            if sh: win32api.keybd_event(16, 0, 2, 0)
            pump(.02)
    elif c == "settle":  # settle [max-sec]: return once the window set and pixels stop changing
        from PIL import ImageGrab
        end = time.time()+float(a[0] if a else 8); last = None; same = 0
        while time.time() < end and same < 4:
            sig = (tuple(w[0] for w in wins()), hash(ImageGrab.grab().resize((480, 270)).tobytes())); same = same+1 if sig == last else 0; last = sig; pump(.15)
    elif c == "wait": pump(float(a[0]))
    else: raise SystemExit("unknown "+c)
    pump(.15)
SC = float(os.environ.get("JAB_SCALE", "1"))
def phys(i): return int((i.x+i.w/2)*SC), int((i.y+i.h/2)*SC)
parts, p = [], []
for x in sys.argv[2:]:
    if x == "--": parts.append(p); p = []
    else: p.append(x)
parts.append(p); sys.stdout.reconfigure(encoding="utf-8")
for q in parts:
    if q: run(q[0], q[1:])
