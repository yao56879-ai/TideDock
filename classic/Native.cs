using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.IO;

static class Win {
    [StructLayout(LayoutKind.Sequential)] internal struct RECT {
        public int left,top,right,bottom;
        public Rectangle Box {get{return Rectangle.FromLTRB(left,top,right,bottom);}}
    }
    [StructLayout(LayoutKind.Sequential,Pack=1)] struct Blend {public byte op,flags,alpha,format;}
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(Point pt,int flags);
    [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr mon,int mode,out uint x,out uint y);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr h,int cmd);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h,int cmd);
    [DllImport("user32.dll",EntryPoint="GetWindowLongW")] static extern int Style(IntPtr h,int which);
    internal delegate bool WindowProc(IntPtr h,IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(WindowProc cb,IntPtr l);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder s,int max);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c,string t);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(int access,bool inherit,int pid);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr handle,int flags,StringBuilder path,ref int length);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h,int k,out int value,int n);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h,IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr h);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr h);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr h,IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr h);
    [DllImport("user32.dll",SetLastError=true)] static extern bool UpdateLayeredWindow(IntPtr h,IntPtr dst,ref Point pt,ref Size sz,IntPtr src,ref Point from,int key,ref Blend blend,int flags);
    [DllImport("user32.dll")] internal static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int hh,uint flags);
    [DllImport("user32.dll")] internal static extern IntPtr GetShellWindow();
    public static float Dpi(Rectangle bounds) {
        uint x,y;
        return GetDpiForMonitor(MonitorFromPoint(new Point(bounds.Left+1,bounds.Top+1),2),0,out x,out y)==0 ? x/96f : 1;
    }
    public static bool ClearDesktop(Rectangle box,IntPtr self) {
        bool clear=true;
        EnumWindows(delegate(IntPtr h,IntPtr l){
            if(h==self||!IsWindowVisible(h)||IsIconic(h))return true;
            RECT r;
            if(!GetWindowRect(h,out r)||!box.IntersectsWith(r.Box))return true;
            string name=Class(h);
            if(name=="Progman"||name=="WorkerW"||name=="Shell_TrayWnd"||name=="Shell_SecondaryTrayWnd"||
                name=="tooltips_class32"||name=="#32768"||name=="SysShadow"||name=="Windows.UI.Core.CoreWindow"&&GetForegroundWindow()!=h)return true;
            int style=Style(h,-20);
            if((style&0x20)!=0)return true;
            // Desktop overlays can have a monitor-sized transparent surface with only a tiny visible widget.
            const int passiveOverlay=0x08000000|0x00080000|0x80;
            if((style&passiveOverlay)==passiveOverlay && h!=GetForegroundWindow())return true;
            int cloak; if(DwmGetWindowAttribute(h,14,out cloak,4)==0 && cloak!=0)return true;
            clear=false;return false;
        },IntPtr.Zero);
        return clear;
    }
    public static string Class(IntPtr h){var sb=new StringBuilder(100);GetClassName(h,sb,100);return sb.ToString();}
    public static void Switch(IntPtr h) {
        if(IsIconic(h)) ShowWindowAsync(h,9);
        SetForegroundWindow(h);
    }
    public static Dictionary<string,IntPtr> Windows() {
        var list=new Dictionary<string,IntPtr>(StringComparer.OrdinalIgnoreCase);
        var names=new Dictionary<int,string>();
        EnumWindows(delegate(IntPtr h,IntPtr l){
            if(!IsWindowVisible(h) || GetWindow(h,4)!=IntPtr.Zero || (Style(h,-20)&0x80)!=0)return true;
            int cloak; if(DwmGetWindowAttribute(h,14,out cloak,4)==0 && cloak!=0)return true;
            int id;GetWindowThreadProcessId(h,out id);string name;
            if(!names.TryGetValue(id,out name)) {
                IntPtr process=OpenProcess(0x1000,false,id);
                if(process==IntPtr.Zero)return true;
                try{
                    int len=1024;var buf=new StringBuilder(len);
                    if(!QueryFullProcessImageName(process,0,buf,ref len))return true;
                    name=Path.GetFileNameWithoutExtension(buf.ToString());
                }finally{CloseHandle(process);}
                names[id]=name;
            }
            if(name=="explorer" && Class(h)!="CabinetWClass")return true;
            if(!list.ContainsKey(name))list.Add(name,h);return true;
        },IntPtr.Zero);
        return list;
    }
    public static void Present(IntPtr hwnd,Bitmap image,Point pos) {
        IntPtr dc=GetDC(IntPtr.Zero), mem=CreateCompatibleDC(dc);
        IntPtr bm=image.GetHbitmap(Color.FromArgb(0)),old=SelectObject(mem,bm);
        try{
            Point zero=new Point();Size size=image.Size; Blend b=new Blend{alpha=255,format=1};
            if(!UpdateLayeredWindow(hwnd,dc,ref pos,ref size,mem,ref zero,0,ref b,2))
                throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        }finally{
            SelectObject(mem,old);DeleteObject(bm);DeleteDC(mem);ReleaseDC(IntPtr.Zero,dc);
        }
    }
    [ComImport,Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ItemImage { [PreserveSig] int GetImage(Size size,uint flags,out IntPtr bitmap); }
    [DllImport("shell32.dll",CharSet=CharSet.Unicode,PreserveSig=true)]
    static extern int SHCreateItemFromParsingName(string path,IntPtr p, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out ItemImage img);
    [StructLayout(LayoutKind.Sequential)] struct Info {
        public int length,width,height; public short planes,bits;
        public int compression,imageSize,xppm,yppm,used,important;
    }
    [DllImport("gdi32.dll")] static extern int GetDIBits(IntPtr dc,IntPtr h,uint first,uint n,IntPtr data,ref Info info,uint usage);
    public static Bitmap AppImage(string path) {
        if(path.EndsWith(".ico",StringComparison.OrdinalIgnoreCase)){
            byte[] bytes=File.ReadAllBytes(path);
            int count=BitConverter.ToUInt16(bytes,4);
            for(int i=0;i<count;i++){
                int at=6+i*16;
                if(bytes[at]!=0)continue;
                int off=BitConverter.ToInt32(bytes,at+12),length=BitConverter.ToInt32(bytes,at+8);
                if(bytes[off]==137)using(var m=new MemoryStream(bytes,off,length))
                    using(var image=Image.FromStream(m))return new Bitmap(image);
            }
        }
        var guid=typeof(ItemImage).GUID; ItemImage item;
        if(SHCreateItemFromParsingName(path,IntPtr.Zero,ref guid,out item)!=0)return null;
        IntPtr hb=IntPtr.Zero;
        try{
            if(item.GetImage(new Size(160,160),5,out hb)!=0||hb==IntPtr.Zero)return null;
            using(var src=Bitmap.FromHbitmap(hb)){
                Info data=new Info{length=Marshal.SizeOf(typeof(Info)),width=src.Width,height=-src.Height,planes=1,bits=32};
                var result=new Bitmap(src.Width,src.Height,PixelFormat.Format32bppPArgb);
                var pixels=result.LockBits(new Rectangle(Point.Empty,src.Size),ImageLockMode.WriteOnly,PixelFormat.Format32bppPArgb);
                IntPtr dc=GetDC(IntPtr.Zero);
                try{
                    GetDIBits(dc,hb,0,(uint)src.Height,pixels.Scan0,ref data,0);
                }finally{ReleaseDC(IntPtr.Zero,dc);result.UnlockBits(pixels);}
                return result;
            }
        }finally{if(hb!=IntPtr.Zero)DeleteObject(hb);Marshal.ReleaseComObject(item);}
    }
}
