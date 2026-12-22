// Drives one window from outside the program: reads it through Windows UI Automation (what screen readers use) and
// posts mouse and key messages to it, so tests neither need the foreground nor move the real pointer.
// Commands arrive as lines on standard input, answers leave as one JSON line each. Compiled by Windows itself (C# 5).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Automation;

public static class Uia {
    [DllImport("user32")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32")] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
    [DllImport("user32")] static extern bool ScreenToClient(IntPtr h, ref Point p);
    [DllImport("user32")] static extern bool GetClientRect(IntPtr h, out Rect r);
    [DllImport("user32")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
    [DllImport("user32")] static extern bool SetProcessDPIAware();
    [DllImport("user32")] static extern bool EnumWindows(Proc p, IntPtr l);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] static extern uint MapVirtualKey(uint c, uint t);
    delegate bool Proc(IntPtr h, IntPtr l);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L, T, R, B; }

    static IntPtr win;
    static long gap;

    static IntPtr Find(uint pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            var s = new StringBuilder(64); GetWindowText(h, s, 64);
            if (p == pid && IsWindowVisible(h) && s.ToString() == "MediaBot") { found = h; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    static string Q(string s) {
        var b = new StringBuilder("\"");
        foreach (char c in s ?? "") {
            if (c == '"' || c == '\\') b.Append('\\').Append(c);
            else if (c < 32 || c > 126) b.Append("\\u").Append(((int)c).ToString("x4"));
            else b.Append(c);
        }
        return b.Append('"').ToString();
    }
    static List<AutomationElement> last = new List<AutomationElement>();
    static AutomationElement Tree() {
        var c = new CacheRequest { TreeScope = TreeScope.Subtree, TreeFilter = Condition.TrueCondition };
        foreach (var p in new[] { AutomationElement.NameProperty, AutomationElement.ControlTypeProperty, AutomationElement.IsEnabledProperty,
            AutomationElement.BoundingRectangleProperty, AutomationElement.HelpTextProperty, ValuePattern.ValueProperty,
            SelectionItemPattern.IsSelectedProperty, TogglePattern.ToggleStateProperty, AutomationElement.HasKeyboardFocusProperty }) c.Add(p);
        using (c.Activate()) return AutomationElement.FromHandle(win);
    }
    static void Walk(AutomationElement e, int parent, StringBuilder b) {
        int id = last.Count;
        last.Add(e);
        var r = e.Cached.BoundingRectangle;
        var o = new Point(0, 0);
        if (!r.IsEmpty) { o = new Point((int)r.X, (int)r.Y); ScreenToClient(win, ref o); }
        object v = e.GetCachedPropertyValue(ValuePattern.ValueProperty, true), s = e.GetCachedPropertyValue(SelectionItemPattern.IsSelectedProperty, true),
            t = e.GetCachedPropertyValue(TogglePattern.ToggleStateProperty, true);
        if (id > 0) b.Append(',');
        b.AppendFormat("{{\"id\":{0},\"up\":{1},\"type\":{2},\"name\":{3},\"help\":{4},\"value\":{5},\"on\":{6},\"sel\":{7},\"check\":{8},\"focus\":{9},\"x\":{10},\"y\":{11},\"w\":{12},\"h\":{13}}}",
            id, parent, Q(e.Cached.ControlType.ProgrammaticName.Substring(12)), Q(e.Cached.Name), Q(e.Cached.HelpText), v is string ? Q((string)v) : "null",
            e.Cached.IsEnabled ? "true" : "false", s is bool && (bool)s ? "true" : "false", t is ToggleState && (ToggleState)t == ToggleState.On ? "true" : "false",
            e.Cached.HasKeyboardFocus ? "true" : "false", o.X, o.Y, r.IsEmpty ? 0 : (int)r.Width, r.IsEmpty ? 0 : (int)r.Height);
        foreach (AutomationElement c in e.CachedChildren) Walk(c, id, b);
    }
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr w);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
    [DllImport("user32.dll")] static extern bool GetKeyboardState(byte[] k);
    [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] k);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    static IntPtr L(int x, int y) { return (IntPtr)((y << 16) | (x & 0xffff)); }
    static string Do(string[] a) {
        switch (a[0]) {
            case "tree":
                last.Clear();
                var b = new StringBuilder("[");
                Walk(Tree(), -1, b);
                return b.Append(']').ToString();
            case "mouse": {  // x y button clicks
                int x = int.Parse(a[1]), y = int.Parse(a[2]);
                bool right = a[3] == "right";
                PostMessage(win, 0x200, IntPtr.Zero, L(x, y));
                for (int i = 0; i < int.Parse(a[4]); i++) {
                    PostMessage(win, right ? 0x204u : 0x201u, (IntPtr)(right ? 2 : 1), L(x, y));
                    PostMessage(win, right ? 0x205u : 0x202u, IntPtr.Zero, L(x, y));
                }
                return "true";
            }
            case "move": PostMessage(win, 0x200, IntPtr.Zero, L(int.Parse(a[1]), int.Parse(a[2]))); return "true";
            case "wheel": {
                var o = new Point(0, 0); ScreenToClient(win, ref o);
                PostMessage(win, 0x200, IntPtr.Zero, L(int.Parse(a[1]), int.Parse(a[2])));
                PostMessage(win, 0x20A, (IntPtr)(int.Parse(a[3]) << 16), L(int.Parse(a[1]) - o.X, int.Parse(a[2]) - o.Y));
                return "true";
            }
            case "key": {  // virtual key, extended
                uint vk = uint.Parse(a[1]), sc = MapVirtualKey(vk, 0), ext = a[2] == "1" ? 1u << 24 : 0;
                PostMessage(win, 0x100, (IntPtr)vk, (IntPtr)(int)(1 | sc << 16 | ext));
                PostMessage(win, 0x101, (IntPtr)vk, (IntPtr)(int)(1 | sc << 16 | ext | 0xC0000000));
                return "true";
            }
            case "hold": {  // virtual key, 1 = down: shares the key state with the window's thread until it is released, without touching the real keyboard
                uint pid, vk = uint.Parse(a[1]), sc = MapVirtualKey(vk, 0), t = GetWindowThreadProcessId(win, out pid), me = GetCurrentThreadId();
                bool down = a[2] == "1";
                if (down && !AttachThreadInput(me, t, true)) throw new Exception("no shared input");
                var k = new byte[256];
                GetKeyboardState(k);
                k[vk] = (byte)(down ? 0x80 : 0);
                if (vk == 0x10) k[0xA0] = k[vk];
                SetKeyboardState(k);
                PostMessage(win, down ? 0x100u : 0x101u, (IntPtr)vk, (IntPtr)(int)(1 | sc << 16 | (down ? 0 : 0xC0000000)));
                Thread.Sleep(80);
                if (!down) AttachThreadInput(me, t, false);
                return "true";
            }
            case "set": ((ValuePattern)last[int.Parse(a[1])].GetCurrentPattern(ValuePattern.Pattern)).SetValue(a.Length > 2 ? a[2] : ""); return "true";
            case "invoke": ((InvokePattern)last[int.Parse(a[1])].GetCurrentPattern(InvokePattern.Pattern)).Invoke(); return "true";
            case "size":  // logical pixels, title bar included
                SetWindowPos(win, IntPtr.Zero, 0, 0, (int)(int.Parse(a[1]) * GetDpiForWindow(win) / 96), (int)(int.Parse(a[2]) * GetDpiForWindow(win) / 96), 0x16);
                return "true";
            case "gap": { var g = Interlocked.Exchange(ref gap, 0); return g.ToString(); }
            case "close": PostMessage(win, 0x10, IntPtr.Zero, IntPtr.Zero); return "true";
            case "shot": {
                Rect r; GetClientRect(win, out r);
                using (var i = new Bitmap(r.R, r.B, PixelFormat.Format24bppRgb)) {
                    using (var g = Graphics.FromImage(i)) {
                        var dc = g.GetHdc();
                        PrintWindow(win, dc, 3);
                        g.ReleaseHdc(dc);
                    }
                    i.Save(a[1], ImageFormat.Png);
                }
                return "true";
            }
        }
        throw new Exception("unknown command " + a[0]);
    }
    public static void Run(uint pid) {
        SetProcessDPIAware();
        var w = Stopwatch.StartNew();
        while ((win = Find(pid)) == IntPtr.Zero) {
            if (w.ElapsedMilliseconds > 60000) return;
            Thread.Sleep(30);
        }
        // how long the window takes to answer: the longest freeze a user would notice
        new Thread(() => {
            for (;;) {
                var t = Stopwatch.StartNew();
                IntPtr r;
                SendMessageTimeout(win, 0, IntPtr.Zero, IntPtr.Zero, 0, 60000, out r);
                if (t.ElapsedMilliseconds > Interlocked.Read(ref gap)) Interlocked.Exchange(ref gap, t.ElapsedMilliseconds);
                Thread.Sleep(20);
            }
        }) { IsBackground = true }.Start();
        var input = new System.IO.StreamReader(Console.OpenStandardInput(), new UTF8Encoding(false));
        Console.WriteLine("\"ready\"");
        string line;
        while ((line = input.ReadLine()) != null) {
            string r;
            try { r = "{\"ok\":" + Do(line.Split('\t')) + "}"; } catch (Exception e) { r = "{\"error\":" + Q(e.GetType().Name + ": " + e.Message) + "}"; }
            Console.WriteLine(r);
        }
    }
}
