using System;
using System.Runtime.InteropServices;
using System.IO;

static class DesktopGrid {
    [ComImport, Guid("85CB6900-4D95-11CF-960C-0080C7F4EE85"), InterfaceType(ComInterfaceType.InterfaceIsIDispatch)]
    interface IShellWindows {
        [DispId(0x60020008)] [return:MarshalAs(UnmanagedType.IDispatch)]
        object FindWindowSW(ref object location, ref object root,int type,out int hwnd,int options);
    }
    [ComImport, Guid("6D5140C1-7436-11CE-8034-00AA006009FA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface Services {
        void QueryService(ref Guid service,ref Guid iid,[MarshalAs(UnmanagedType.Interface)]out Browser browser);
    }
    [ComImport, Guid("000214E2-0000-0000-C000-000000000046"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface Browser {
        void GetWindow();void Help();void Insert();void Set();void Remove();void Status();void Modeless();
        void Translate();void Browse();void Stream();void Control();void Send();
        void QueryActiveShellView([MarshalAs(UnmanagedType.IUnknown)]out object view);
    }
    [ComImport,Guid("1af3a467-214f-4298-908e-06b03e0b39f9"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface View2 {
        void Mode(); void SetMode(); void Folder(); void Item(); void Count(); void Items();
        void Selection(); void Focus(); void Position(); void Spacing(); void DefaultSpacing();
        void AutoArrange(); void Select(); void SelectAndPosition();
        void SetGroupBy(); void GetGroupBy(); void SetViewProperty(); void GetViewProperty();
        void SetTileViewProperties(); void SetExtendedTileViewProperties(); void SetText();
        void SetCurrentFolderFlags(uint mask,uint values);
        void GetCurrentFolderFlags(out uint flags);
    }
    public static bool Hidden(bool? hide=null) {
        const uint NoIcons=0x1000;
        IShellWindows shell=null; Services provider=null; Browser b=null; object raw=null;
        try {
            shell=(IShellWindows)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("9BA05972-F6A8-11CF-A442-00A0C90A8F39")));
            int h; object desktop=0,unused=null;
            provider=(Services)shell.FindWindowSW(ref desktop,ref unused,8,out h,1);
            Guid service=new Guid("4C96BE40-915C-11CF-99D3-00AA004AE837"),iid=typeof(Browser).GUID;
            provider.QueryService(ref service,ref iid,out b);
            b.QueryActiveShellView(out raw);
            var view=(View2)raw;
            if(hide.HasValue)view.SetCurrentFolderFlags(NoIcons,hide.Value ? NoIcons : 0u);
            uint flags;view.GetCurrentFolderFlags(out flags);
            return (flags&NoIcons)!=0;
        } finally {
            if(raw!=null)Marshal.ReleaseComObject(raw);
            if(b!=null)Marshal.ReleaseComObject(b);
            if(provider!=null)Marshal.ReleaseComObject(provider);
            if(shell!=null)Marshal.ReleaseComObject(shell);
        }
    }
}

static class DesktopIcons {
    static readonly string marker=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"icons.state");
    static bool HasRecord(){return File.Exists(marker) && File.ReadAllText(marker).Trim()=="restore-visible";}
    public static void Start(){
        try{
            if(DesktopGrid.Hidden())return;
            File.WriteAllText(marker,"restore-visible");
            if(!DesktopGrid.Hidden(true))File.WriteAllText(marker,"restored");
        }catch{Restore();}
    }
    public static string ActionText(){
        try{return DesktopGrid.Hidden()?"显示桌面图标":"收起桌面图标";}
        catch{return null;}
    }
    public static void Toggle(){
        try {
            bool hide=!DesktopGrid.Hidden();
            if(hide)File.WriteAllText(marker,"restore-visible");
            if(DesktopGrid.Hidden(hide)!=hide)throw new InvalidOperationException();
            if(!hide)File.WriteAllText(marker,"restored");
        }catch{
            System.Windows.Forms.MessageBox.Show("未能切换图标。请在桌面空白处右键，选择「查看 → 显示桌面图标」。","潮汐 Dock");
        }
    }
    public static void Restore(){
        try {
            if(!HasRecord())return;
            if(!DesktopGrid.Hidden() || !DesktopGrid.Hidden(false))File.WriteAllText(marker,"restored");
        }catch{}
    }
}
