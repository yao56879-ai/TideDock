using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Windows.Forms;
using System.Diagnostics;
using System.IO;

sealed class DockPanel:Form {
    readonly Tide app;
    readonly Lens lens;
    readonly Rectangle screen;
    readonly Point origin;
    readonly float dpi;
    readonly Bitmap frame;
    readonly Timer timer=new Timer();
    readonly Stopwatch clock=Stopwatch.StartNew();
    long last,opened,revealedUntil;
    bool changed=true,smartHide,inFullScreen,hovered;
    int down=-1;
    float prevX;
    TideMenu menu;
    DesktopShelf shelf;
    readonly Rectangle area;
    readonly float factor;
    const float SlideSpeed=21;
    public DockPanel(Tide app,Rectangle bounds,float factor,int id,Rectangle area) {
        this.app=app; screen=bounds;this.area=area;this.factor=factor; lens=new Lens(app.VisibleItems){Theme=app.Coast.Theme};
        dpi=Lens.Scale(factor,area,lens.Width);
        var size=lens.PixelSize(dpi);
        origin=Lens.Origin(area,size);
        frame=new Bitmap(size.Width,size.Height,PixelFormat.Format32bppPArgb);
        AutoScaleMode=AutoScaleMode.None; FormBorderStyle=FormBorderStyle.None;
        StartPosition=FormStartPosition.Manual; ShowInTaskbar=false; TopMost=true;
        Text="潮汐 Dock "+id; Bounds=new Rectangle(origin,size);
        timer.Tick+=(s,e)=>TickFrame(); timer.Interval=16;
    }
    protected override bool ShowWithoutActivation {get{return true;}}
    protected override CreateParams CreateParams {get{var cp=base.CreateParams;cp.ExStyle|=0x80000|0x80|0x8000000;return cp;}}
    protected override void OnShown(EventArgs e){
        base.OnShown(e);Win.SetWindowPos(Handle,(IntPtr)(-1),origin.X,origin.Y,frame.Width,frame.Height,0x10);
        TickFrame();timer.Start();
    }
    protected override void OnFormClosing(FormClosingEventArgs e){
        if(e.CloseReason==CloseReason.WindowsShutDown)DesktopIcons.Restore();
        base.OnFormClosing(e);
    }
    protected override void Dispose(bool disposing){
        if(disposing){timer.Dispose();frame.Dispose();if(menu!=null)menu.Dispose();if(shelf!=null)shelf.Dispose();}
        base.Dispose(disposing);
    }
    public void RefreshState(bool dirty,bool flash) {
        if(IsDisposed)return;
        if(lens.Theme!=app.Coast.Theme){
            lens.Theme=app.Coast.Theme;dirty=true;
            if(shelf!=null&&!shelf.IsDisposed){shelf.Theme=lens.Theme;shelf.Invalidate();}
        }
        if(menu!=null&&!menu.IsDisposed&&menu.Visible)menu.Sync(app.Coast);
        changed|=dirty;
        if(flash){opened=clock.ElapsedMilliseconds;Win.SetWindowPos(Handle,(IntPtr)(-1),0,0,0,0,0x13);}
        var h=Win.GetForegroundWindow();
        string cls=Win.Class(h);
        Win.RECT r;
        bool full=false,hide=false;
        if(h!=IntPtr.Zero && h!=Handle && cls!="Progman" && cls!="WorkerW" && cls!="Shell_TrayWnd" && cls!="Shell_SecondaryTrayWnd" && cls!="Windows.UI.Core.CoreWindow" && Win.GetWindowRect(h,out r)){
            if(r.Box.Contains(screen) && !Win.IsZoomed(h))full=true;
            hide=Win.IsZoomed(h) && r.Box.Contains(new Point(screen.Right-80,screen.Top+screen.Height/2));
        }
        smartHide=app.Smart && hide;
        if(full!=inFullScreen){inFullScreen=full;if(full)Hide();else{changed=true;Show();}}
        if(!full && changed)TickFrame();
    }
    float Along(Point p){return (p.Y-origin.Y-frame.Height/2f)/dpi;}
    float Across(Point p){return Lens.Across(p,origin,frame.Size,dpi);}
    void TickFrame() {
        if(IsDisposed||inFullScreen||!IsHandleCreated)return;
        long now=clock.ElapsedMilliseconds;
        float dt=Math.Max(1,Math.Min(32,now-last))*.001f;last=now;
        Point mouse=Cursor.Position; float x=Along(mouse),y=Across(mouse);
        if(shelf!=null&&!shelf.IsDisposed)shelf.CheckOutside(mouse,lens.Inside(x,y),Control.MouseButtons);
        bool inMenu=(menu!=null&&menu.Visible)||(shelf!=null&&!shelf.IsDisposed&&shelf.Visible);
        bool over=lens.Progress>.85f && lens.Inside(x,y);
        bool wake=Math.Abs(x)<80 && y>=1 && y<14;
        if(lens.Progress<1 && now<revealedUntil && Math.Abs(x)<lens.RestWidth/2 && y<=Lens.Inset+Lens.Glass && y>=0)revealedUntil=now+750;
        bool keep=hovered && y>=Lens.Inset-4 && y<Lens.Line+101 && Math.Abs(x)<lens.BarWidth/2+5;
        bool active=over||keep;
        if(inMenu)active=false;
        if(wake||active||inMenu)revealedUntil=now+750;
        float to=(smartHide && now>revealedUntil && now-opened>9500 && down<0)?0:1;
        float p=lens.Progress;
        if(to!=p){
            p+=(to-p)*(float)(1-Math.Exp(-dt*SlideSpeed));
            lens.Progress=Math.Abs(to-p)<.005f?to:p;changed=true;
        }
        float z=active?1:0;
        if(z!=lens.Zoom || (active&&Math.Abs(prevX-x)>.01f)){
            float zoom=lens.Zoom+(z-lens.Zoom)*(float)(1-Math.Exp(-dt*(active?28:22)));
            if(active)prevX=x;
            lens.Arrange(prevX,Math.Abs(zoom-z)<.005f?z:zoom);changed=true;
        }
        hovered=active;
        int hit=active?lens.Hit(x,y):-1;
        if(hit!=lens.Hot){lens.Hot=hit;changed=true;}
        if(changed){lens.Draw(frame,dpi,down);Win.Present(Handle,frame,origin);changed=false;}
        int ms=hovered || lens.Zoom!=z || lens.Progress!=to || wake?15:inMenu?30:86;
        if(timer.Interval!=ms)timer.Interval=ms;
    }
    protected override void OnMouseMove(MouseEventArgs e){
        base.OnMouseMove(e);
        if(timer.Interval>15) TickFrame();
    }
    protected override void OnMouseDown(MouseEventArgs e) {
        if(e.Button==MouseButtons.Left){
            Point pt=PointToScreen(e.Location);down=lens.Hit(Along(pt),Across(pt));
            if(down>=0){Capture=true;changed=true;TickFrame();}
        }
        base.OnMouseDown(e);
    }
    void OpenItem(DockItem item){
        if(shelf!=null&&!shelf.IsDisposed){shelf.Close();if(item.Shelf)return;}
        if(item.Manage){BeginInvoke(new Action(()=>app.EditIcons(area,factor,-1,false)));return;}
        if(item.NextPage){BeginInvoke(new Action(app.NextPage));return;}
        if(!item.Shelf){item.Invoke(false);return;}
        try{
            int anchor=origin.Y+frame.Height/2+(int)Math.Round(lens.Unscaled[lens.Items.IndexOf(item)]*dpi);
            shelf=new DesktopShelf(area,dpi,factor,app.Items,anchor){Theme=lens.Theme};
            shelf.Show();
        }catch{item.Invoke(false);}
    }
    protected override void OnMouseUp(MouseEventArgs e) {
        var pt=PointToScreen(e.Location);int hit=lens.Hit(Along(pt),Across(pt));
        if(e.Button==MouseButtons.Left) {
            int was=down;down=-1;Capture=false;changed=true;TickFrame();
            if(was>=0 && hit==was)OpenItem(lens.Items[hit]);
        }else if(e.Button==MouseButtons.Right){
            if(menu!=null)menu.Dispose();
            menu=new TideMenu(area,factor,app.Links.Count,app.Coast.Theme);
            int target=hit<0?-1:app.Items.IndexOf(lens.Items[hit]);
            if(target>=0&&!app.Items[target].Manage){
                var item=app.Items[target];
                string label=item.Label.Length>26?item.Label.Substring(0,25)+"…":item.Label;
                menu.Items.Add(TideMenu.Row("打开 "+label,"open",()=>BeginInvoke(new Action(()=>OpenItem(item))),null,item.Tile));
                if(item.OpenWindow!=IntPtr.Zero)menu.Items.Add(TideMenu.Row("再次启动","again",()=>item.Invoke(true)));
            }
            menu.Items.Add(TideMenu.Row("管理图标…","manage",()=>BeginInvoke(new Action(()=>app.EditIcons(area,factor,target,false)))));
            if(target>=0&&target<app.Links.Count)
                menu.Items.Add(TideMenu.Row("从侧栏移除…","remove",()=>BeginInvoke(new Action(()=>app.EditIcons(area,factor,target,true)))));
            menu.Items.Add(new ToolStripSeparator());
            app.Coast.Menu(menu,this,area,factor);
            string action=DesktopIcons.ActionText();
            if(action!=null)menu.Items.Add(TideMenu.Row(action,action.StartsWith("显示")?"eye":"hide",DesktopIcons.Toggle));
            var smart=TideMenu.Row("窗口最大化时自动收起","smart",app.ToggleSmart);
            smart.Checked=app.Smart;menu.Items.Add(smart);
            int screens=Screen.AllScreens.Length;
            menu.Items.Add(TideMenu.Row(screens==2?"展开两屏侧栏":screens>2?"展开所有侧栏":"展开侧栏","screens",app.Pop));
            menu.Items.Add(new ToolStripSeparator());
            var exit=TideMenu.Row("退出潮汐 Dock","power",()=>BeginInvoke(new Action(app.Stop)),"恢复桌面图标");
            exit.Text="退出潮汐 Dock 并恢复图标";menu.Items.Add(exit);
            // The dock is non-activating on hover. Give the menu a keyboard owner only for this popup.
            IntPtr previous=Win.GetForegroundWindow();
            if(previous!=Handle){
                Win.Switch(Handle);
                menu.Closed+=(s,a)=>{
                    if(!IsDisposed&&IsHandleCreated&&Win.GetForegroundWindow()==Handle&&previous!=IntPtr.Zero&&
                       Win.IsWindowVisible(previous)&&!Win.IsIconic(previous))Win.Switch(previous);
                };
            }
            menu.ShowAt(pt,area.Right-(int)Math.Ceiling((Lens.Inset+Lens.Glass)*dpi));
        }
        base.OnMouseUp(e);
    }
}
