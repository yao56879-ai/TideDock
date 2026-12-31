using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.IO;
using System.Linq;
using System.Windows.Forms;

sealed class DesktopShelf : Form {
    internal sealed class Row {
        public string PathName,Label;
        public Rectangle Box;
        public bool Folder,All;
    }
    internal readonly List<Row> rows=new List<Row>();
    readonly ToolTip tip=new ToolTip { InitialDelay=400,ReshowDelay=100,ShowAlways=true };
    readonly float scale;
    const int W=370;
    readonly int height,filesTop;
    readonly int folders,documents;
    int hot=-1,pressed=-1;
    bool shown;
    IntPtr focusAtOpen;
    static int Priority(string name){
        switch(name.ToLowerInvariant()){case "project":return 0;case "组会":return 1;case "网盘":return 2;case "game":return 3;default:return 4;}
    }
    public DesktopShelf(Rectangle area,float dockScale,float factor,List<DockItem> items,int anchor) {
        string desk=Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
        var pinned=new HashSet<string>(items.Select(t=>t.PathName),StringComparer.OrdinalIgnoreCase);
        var entries=new DirectoryInfo(desk).GetFileSystemInfos().Where(p=>
            (p.Attributes & (FileAttributes.Hidden|FileAttributes.System))==0 && !p.Name.StartsWith("~$") && !pinned.Contains(p.FullName)).ToArray();
        var dirs=entries.OfType<DirectoryInfo>().OrderBy(d=>Priority(d.Name)).ThenBy(d=>d.Name).ToArray();
        var files=entries.OfType<FileInfo>().OrderByDescending(f=>f.LastWriteTimeUtc).ToArray();
        folders=dirs.Length;documents=files.Length;
        int n=0;
        foreach(var dir in dirs.Take(6)){
            rows.Add(new Row{PathName=dir.FullName,Label=dir.Name,Folder=true,Box=new Rectangle(16+n%2*173,61+n/2*53,165,45)});
            n++;
        }
        filesTop=61+((n+1)/2)*53+9;
        int y=filesTop+32;
        foreach(var f in files.Take(7)){
            rows.Add(new Row{PathName=f.FullName,Label=f.Name,Box=new Rectangle(12,y,346,44)});
            y+=46;
        }
        if(documents==0)y+=35;
        rows.Add(new Row{Label="打开桌面文件夹",PathName=desk,All=true,Box=new Rectangle(12,y+12,346,42)});
        height=y+66;
        scale=Math.Min(factor,Math.Min((area.Height-32f)/height,(area.Width-140*dockScale)/W));
        int widthPx=(int)Math.Ceiling(W*scale),heightPx=(int)Math.Ceiling(height*scale);
        int left=area.Right-(int)Math.Round((Lens.Inset+Lens.Glass+16)*dockScale)-widthPx;
        int top=Math.Max(area.Top+12,Math.Min(area.Bottom-heightPx-12,anchor-(int)(76*scale)));
        Text="潮汐 · 桌面文件";ShowInTaskbar=false;TopMost=true;
        FormBorderStyle=FormBorderStyle.None;StartPosition=FormStartPosition.Manual;
        AutoScaleMode=AutoScaleMode.None;Bounds=new Rectangle(left,top,widthPx,heightPx);
        DoubleBuffered=true;BackColor=Theme.Surface;
        using(var border=Art.Round(0,0,widthPx,heightPx,20*scale))Region=new Region(border);
    }
    protected override CreateParams CreateParams{get{var p=base.CreateParams;p.ExStyle|=0x80;return p;}}
    protected override void OnShown(EventArgs e){
        base.OnShown(e); shown=true;
        Activate();
        if(Win.GetForegroundWindow()!=Handle)Win.Switch(Handle);
        focusAtOpen=Win.GetForegroundWindow();
    }
    public void CheckOutside(Point pt,bool overDock,MouseButtons buttons){
        if(!shown||IsDisposed)return;
        IntPtr current=Win.GetForegroundWindow();
        if((current!=IntPtr.Zero&&current!=focusAtOpen&&current!=Handle) ||
           (buttons!=MouseButtons.None&&!overDock&&!Bounds.Contains(pt)))Close();
    }
    protected override void OnDeactivate(EventArgs e){base.OnDeactivate(e);if(shown&&!IsDisposed)Close();}
    protected override void Dispose(bool disposing){if(disposing)tip.Dispose();base.Dispose(disposing);}
    DockTheme theme=DockTheme.Day;
    internal DockTheme Theme{get{return theme;}set{theme=value;BackColor=theme.Surface;}}
    static void Box(Graphics g,Color color,Rectangle box,int r){
        using(var path=Art.Round(box.X,box.Y,box.Width,box.Height,r))
        using(var b=new SolidBrush(color))g.FillPath(b,path);
    }
    static void Caption(Graphics g,string value,Rectangle box,Color color,float size,bool bold=false,bool center=false){
        using(var f=new Font("Microsoft YaHei UI",size,bold?FontStyle.Bold:FontStyle.Regular,GraphicsUnit.Pixel))
        using(var b=new SolidBrush(color))
        using(var fmt=new StringFormat{Alignment=center?StringAlignment.Center:StringAlignment.Near,LineAlignment=StringAlignment.Center,
            Trimming=StringTrimming.EllipsisCharacter,FormatFlags=StringFormatFlags.NoWrap})
            g.DrawString(value,f,b,box,fmt);
    }
    internal void PaintSheet(Graphics g){
        g.SmoothingMode=SmoothingMode.AntiAlias;g.TextRenderingHint=TextRenderingHint.ClearTypeGridFit;
        g.ScaleTransform(scale,scale);
        using(var bg=new SolidBrush(Theme.Surface))g.FillRectangle(bg,0,0,W+1,height+1);
        using(var line=new Pen(Theme.Rule,1.4f))
        using(var edge=Art.Round(.7f,.7f,W-1.4f,height-1.4f,20))g.DrawPath(line,edge);
        Caption(g,"桌面文件",new Rectangle(18,12,170,39),Theme.Ink,19,true);
        Caption(g,(folders>6?"前 6 个":"共 "+folders+" 个")+"文件夹",new Rectangle(243,16,111,32),Theme.Hint,12,false,true);
        Caption(g,documents>7?"最近修改 · 7 / "+documents:"文件  ·  "+documents,new Rectangle(18,filesTop-3,300,28),Theme.Hint,13,true);
        if(documents==0)Caption(g,"暂无散放的文件",new Rectangle(18,filesTop+30,300,30),Theme.Hint,14);
        for(int k=0;k<rows.Count;k++){
            var row=rows[k];var box=row.Box;
            int x=box.X+12,y=box.Y+box.Height/2;
            if(k==hot || row.Folder)Box(g,k==hot?Theme.Pressed:Theme.Hover,box,10);
            if(row.All){
                using(var p=new Pen(Theme.Rule))g.DrawLine(p,20,box.Y-6,W-20,box.Y-6);
                Caption(g,row.Label,new Rectangle(x-4,box.Y,275,box.Height),Theme.Accent,14,true);
                using(var p=new Pen(Theme.Accent,1.8f)){
                    p.StartCap=p.EndCap=LineCap.Round;p.LineJoin=LineJoin.Round;
                    g.DrawLine(p,325,y,340,y);g.DrawLines(p,new[]{new Point(334,y-6),new Point(340,y),new Point(334,y+6)});
                }
            }else if(row.Folder){
                Box(g,Art.C("F7A935"),new Rectangle(x,y-10,13,8),3);
                Box(g,Art.C("F7A935"),new Rectangle(x,y-7,25,17),3);
                Box(g,Art.C("FFDB7C"),new Rectangle(x,y-4,25,15),3);
                Caption(g,row.Label,new Rectangle(x+34,box.Y,box.Width-54,box.Height),Theme.Ink,15);
            }else{
                string ext=Path.GetExtension(row.PathName).ToLowerInvariant();
                string color="467D98",mark="···";
                if(ext==".docx"||ext==".doc"){color="256BCA";mark="W";}
                if(ext==".pptx"||ext==".ppt"){color="C55334";mark="P";}
                if(ext==".xlsx"||ext==".xls"){color="178064";mark="X";}
                if(ext==".pdf"){color="CF4544";mark="PDF";}
                Box(g,Art.C(color),new Rectangle(x,y-13,27,27),6);
                Caption(g,mark,new Rectangle(x-1,y-13,29,27),Color.White,mark.Length==1?14:10,true,true);
                Caption(g,row.Label,new Rectangle(x+37,box.Y,box.Width-55,box.Height),Theme.Ink,14);
            }
        }
    }
    protected override void OnPaint(PaintEventArgs e){PaintSheet(e.Graphics);}
    int Hit(Point p){return rows.FindIndex(row=>row.Box.Contains((int)(p.X/scale),(int)(p.Y/scale)));}
    void Hover(int i){
        if(i==hot)return;hot=i;
        Cursor=hot<0?Cursors.Default:Cursors.Hand;
        tip.SetToolTip(this,hot>=0&&!rows[hot].All?rows[hot].Label:"");
        Invalidate();
    }
    protected override void OnMouseMove(MouseEventArgs e){Hover(Hit(e.Location));}
    protected override void OnMouseLeave(EventArgs e){Hover(-1);}
    protected override void OnMouseDown(MouseEventArgs e){pressed=e.Button==MouseButtons.Left?Hit(e.Location):-1;}
    protected override void OnMouseUp(MouseEventArgs e){
        int id=Hit(e.Location);
        if(id>=0 && pressed==id && e.Button==MouseButtons.Left)Launch(id);
        pressed=-1;
    }
    void Launch(int id){
        string path=rows[id].PathName;
        Close();
        try{Process.Start(new ProcessStartInfo(path){UseShellExecute=true});}
        catch{MessageBox.Show("未能打开这个项目。请重新展开桌面文件，确认它仍在原处。","潮汐 Dock");}
    }
    protected override bool ProcessCmdKey(ref Message m,Keys key){
        if(key==Keys.Escape){Close();return true;}
        if(key==Keys.Enter && hot>=0){Launch(hot);return true;}
        if(key==Keys.Up || key==Keys.Left){Hover(hot<=0?rows.Count-1:hot-1);return true;}
        if(key==Keys.Down || key==Keys.Right || key==Keys.Tab){Hover((hot+1)%rows.Count);return true;}
        return base.ProcessCmdKey(ref m,key);
    }
}
