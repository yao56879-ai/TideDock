using System;
using System.Runtime.InteropServices;

public static class TideDesktop
{
    [StructLayout(LayoutKind.Sequential)]
    public struct ScreenRect { public int left, top, right, bottom; }
    [ComImport, Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IDesktopWallpaper
    {
        void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)]string monitor, [MarshalAs(UnmanagedType.LPWStr)]string path);
        [return: MarshalAs(UnmanagedType.LPWStr)] string GetWallpaper([MarshalAs(UnmanagedType.LPWStr)]string monitor);
        [return: MarshalAs(UnmanagedType.LPWStr)] string GetMonitorDevicePathAt(uint index);
        uint GetMonitorDevicePathCount();
        ScreenRect GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)]string monitor);
        void SetBackgroundColor(uint color);
        uint GetBackgroundColor();
        void SetPosition(int pos);
        int GetPosition();
    }
    static IDesktopWallpaper api = (IDesktopWallpaper)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD")));
    public static uint Count() { return api.GetMonitorDevicePathCount(); }
    static string Monitor(uint n) { return api.GetMonitorDevicePathAt(n); }
    public static ScreenRect Rect(uint n) {
        string monitor=Monitor(n);
        try { return api.GetMonitorRECT(monitor); }
        catch(COMException e) {
            // Windows may keep the detached display's ID and return E_FAIL for its rectangle.
            if(e.ErrorCode!=unchecked((int)0x80004005))throw;
            return new ScreenRect();
        }
    }
    public static string PathAt(uint n) { return api.GetWallpaper(Monitor(n)); }
    public static int Position() { return api.GetPosition(); }
    public static void Position(int v) { api.SetPosition(v); }
    public static void Set(uint n, string path) { api.SetWallpaper(Monitor(n),path); }
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr SendMessageTimeout(IntPtr h, uint m, UIntPtr w, string s, uint flags, uint timeout, out UIntPtr result);
    [DllImport("shell32.dll", CharSet=CharSet.Unicode)]
    static extern void SHChangeNotify(int ev, uint flags, string path, IntPtr p);
    public static void NotifyLink(string path) { SHChangeNotify(0x2000,5,path,IntPtr.Zero); }
    public static void Refresh() { Refresh(500); }
    public static void Refresh(uint timeout) {
        UIntPtr result;
        SendMessageTimeout((IntPtr)65535,0x1a,UIntPtr.Zero,"ImmersiveColorSet",2,timeout,out result);
    }
}
