"""Fill the native open dialog of <pid> with a path and accept: python pick.py pid path"""
import sys,time,win32gui,win32process,win32con
pid,path=int(sys.argv[1]),sys.argv[2]
def dlg():
    r=[]
    win32gui.EnumWindows(lambda h,_: r.append(h) if win32process.GetWindowThreadProcessId(h)[1]==pid and win32gui.IsWindowVisible(h) and win32gui.GetClassName(h)=="#32770" else None,None); return r
for _ in range(200): # the first dialog on a busy machine can take long
    if dlg(): break
    time.sleep(.2)
h=dlg()[0]; time.sleep(.8); ed=[];bt=[]
def c(w,_):
    k=win32gui.GetClassName(w)
    if k=="Edit" and win32gui.IsWindowVisible(w): ed.append(w)
    if k=="Button" and win32gui.GetDlgCtrlID(w)==1: bt.append(w)
win32gui.EnumChildWindows(h,c,None); print(win32gui.GetWindowText(h),ed,bt)
win32gui.SendMessage(ed[-1],win32con.WM_SETTEXT,0,path); time.sleep(.2)
win32gui.PostMessage(bt[0],win32con.BM_CLICK,0,0); time.sleep(1); print("open dialogs left:",dlg())
