using System;
using System.Windows.Forms;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Threading;
using System.Diagnostics;
using System.Reflection;
[assembly:AssemblyTitle("潮汐 Dock")]
[assembly:AssemblyProduct("潮汐 Dock")]
[assembly:AssemblyVersion("3.6.1.0")]
sealed class Tide:ApplicationContext {
    static readonly string KeepVisible=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"always-visible.txt");
    public bool Smart=!File.Exists(KeepVisible)||File.ReadAllText(KeepVisible).Trim()!="1";
    internal readonly Seaside Coast=new Seaside(AppDomain.CurrentDomain.BaseDirectory);
    internal List<DockItem> Items;
    internal List<DockLink> Links;
    readonly IconSettings settings=new IconSettings(AppDomain.CurrentDomain.BaseDirectory);
    internal List<DockItem> VisibleItems;
    IconManager editor;
    int page;
    const int PageSize=19;
    readonly List<DockPanel> views=new List<DockPanel>();
    readonly System.Windows.Forms.Timer timer=new System.Windows.Forms.Timer();
    readonly EventWaitHandle quit,show,toggle;
    readonly List<DesktopClock> clocks=new List<DesktopClock>();
    string monitors;
    int tick;
    bool stopping=false;
    public Tide(EventWaitHandle stopEvent,EventWaitHandle popEvent,EventWaitHandle toggleEvent=null){
        quit=stopEvent;show=popEvent;toggle=toggleEvent;
        Coast.MatchWallpaper();
        Links=settings.Read();Items=DockItem.Make(Links);
        SetScreens();
        UpdateWindows(true);
        timer.Interval=280;
        timer.Tick+=(s,e)=>{
            if(quit.WaitOne(0)){Stop();return;}
            if(show.WaitOne(0))Pop();
            if(toggle!=null&&toggle.WaitOne(0))Coast.ToggleColors();
            Coast.Tick();
            foreach(var face in clocks)face.Sync();
            if(++tick%4==0){SetScreens();UpdateWindows(false);}
            else foreach(var view in views)view.RefreshState(false,false);
        };
        timer.Start();
    }
    public void ToggleSmart(){
        Smart=!Smart;
        File.WriteAllText(KeepVisible,Smart?"0":"1");
        Pop();
    }
    void SetScreens(){
        var screens=Screen.AllScreens.OrderByDescending(s=>s.Primary).ThenBy(s=>s.Bounds.Left).ToArray();
        string signature=String.Join(";",screens.Select(s=>s.Bounds.ToString()+s.WorkingArea.ToString()+"@"+Win.Dpi(s.Bounds)));
        if(monitors==signature || screens.Length==0)return;
        ShowPanels(screens);
        foreach(var face in clocks)face.Dispose();
        clocks.Clear();
        foreach(var screen in screens){
            var face=new DesktopClock(screen.WorkingArea,clocks.Count+1);
            clocks.Add(face);
            face.Sync();
        }
        monitors=signature;
        Coast.ScreensChanged();
    }
    int Pages{get{return Items.Count<=PageSize+1?1:(Items.Count+PageSize-1)/PageSize;}}
    void ShowPanels(Screen[] screens){
        foreach(var v in views)v.Dispose();
        views.Clear();
        if(VisibleItems!=null)foreach(var i in VisibleItems)if(i.NextPage)i.Tile.Dispose();
        page=Math.Max(0,Math.Min(page,Pages-1));
        VisibleItems=Items;
        if(Pages>1){
            VisibleItems=Items.Skip(page*PageSize).Take(PageSize).ToList();
            VisibleItems.Add(new DockItem{Label="下一页  ·  "+(page+1)+" / "+Pages,NextPage=true,Split=true,Tile=Art.Draw("next",null)});
        }
        foreach(var screen in screens){
            var view=new DockPanel(this,screen.Bounds,Win.Dpi(screen.Bounds),views.Count+1,screen.WorkingArea);
            views.Add(view);view.Show();
        }
    }
    void RefreshPanels(){
        ShowPanels(Screen.AllScreens.OrderByDescending(s=>s.Primary).ThenBy(s=>s.Bounds.Left).ToArray());
        UpdateWindows(true);
    }
    public void NextPage(){page=(page+1)%Pages;RefreshPanels();}
    public void EditIcons(Rectangle area,float factor,int selected,bool remove){
        if(stopping)return;
        if(editor!=null){editor.Activate();return;}
        using(var dialog=new IconManager(area,factor,settings,Links,selected,remove)){
            editor=dialog;
            try{
                if(dialog.ShowDialog()!=DialogResult.OK||stopping)return;
                ApplyLinks(dialog.Result,dialog.FocusIndex);
            }finally{editor=null;}
        }
    }
    void ApplyLinks(List<DockLink> links,int selected){
        var previous=Items;
        var next=DockItem.Make(links);
        bool before=previous.Exists(i=>i.Shelf),after=next.Exists(i=>i.Shelf);
        Links=links;Items=next;
        page=Pages>1?Math.Max(selected,0)/PageSize:0;
        RefreshPanels();
        foreach(var old in previous)old.Tile.Dispose();
        if(before&&!after)DesktopIcons.Restore();
        if(!before&&after)DesktopIcons.Start();
    }
    void UpdateWindows(bool pop){
        var all=Win.Windows();bool changed=false;
        foreach(var i in Items){
            if(i.ProcessName==null)continue;
            IntPtr h=IntPtr.Zero;
            foreach(var name in i.ProcessName.Split('|'))if(all.TryGetValue(name,out h))break;
            if(i.OpenWindow!=h){i.OpenWindow=h;changed=true;}
        }
        foreach(var v in views)v.RefreshState(changed,pop);
    }
    public void Pop(){UpdateWindows(true);}
    public void Stop(){
        if(stopping)return;
        stopping=true;timer.Stop();
        if(editor!=null)editor.Close();
        if(VisibleItems!=null)foreach(var i in VisibleItems)if(i.NextPage)i.Tile.Dispose();
        foreach(var face in clocks)face.Dispose();
        foreach(var v in views)v.Dispose();
        foreach(var item in Items)item.Tile.Dispose();
        ExitThread();
    }
    [STAThread] public static void Main(string[] args){
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        using(var single=new Mutex(false,@"Local\TideDock.Active.1"))
        using(var quit=new EventWaitHandle(false,EventResetMode.AutoReset,@"Local\TideDock.Quit.1"))
        using(var toggle=new EventWaitHandle(false,EventResetMode.AutoReset,@"Local\TideDock.ToggleColors.1"))
        using(var pop=new EventWaitHandle(false,EventResetMode.AutoReset,@"Local\TideDock.Pop.1")){
            bool stop=args.Contains("--exit");
            bool flip=args.Contains("--toggle-colors");
            bool mine;
            try{mine=single.WaitOne(0);}catch(AbandonedMutexException){mine=true;}
            if(!mine){if(stop)quit.Set();else if(flip)toggle.Set();else pop.Set();return;}
            var colors=new ShellColors(AppDomain.CurrentDomain.BaseDirectory);
            if(flip||stop){
                try{
                    if(stop){DesktopIcons.Restore();colors.Restore();}
                    else colors.Apply(ShellPalette.Read().Light==1?"Night":"Day");
                }catch{MessageBox.Show("配色未能更新，请检查 Windows 的个性化设置。","潮汐 Dock");}
                finally{single.ReleaseMutex();}
                return;
            }
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.ThrowException);
            try{
                var app=new Tide(quit,pop,toggle);
                if(app.views.Count>0 && app.Items.Exists(item=>item.Shelf))DesktopIcons.Start();
                Application.Run(app);
            }catch(Exception ex){
                DesktopIcons.Restore();
                MessageBox.Show("侧栏暂时无法运行。\n"+ex.Message,"潮汐 Dock");
            }finally{
                DesktopIcons.Restore();
                try{colors.Restore();}
                catch{MessageBox.Show("未能还原配色，可再次运行退出脚本。","潮汐 Dock");}
                single.ReleaseMutex();
            }
        }
    }
}
