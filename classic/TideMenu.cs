using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using System.Reflection;
using System.Linq;

// Keep the normal Windows drop-down, keyboard navigation, check states and actions.
sealed class TideMenu:ContextMenuStrip {
    public static readonly Icon AppIcon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);
    static readonly Bitmap Portrait=LoadPortrait();
    static Bitmap LoadPortrait(){
        using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("Tide.Portrait"))
        using(var image=new Bitmap(stream))return new Bitmap(image);
    }
    sealed class Detail {
        public string Title,Value,Symbol;
        public Image Tile;
    }
    public static ToolStripMenuItem Row(string title,string symbol,Action perform,string value=null,Image tile=null){
        var row=new ToolStripMenuItem(title+(String.IsNullOrEmpty(value)?"":"   "+value)){
            Tag=new Detail{Title=title,Value=value,Symbol=symbol,Tile=tile}
        };
        if(perform!=null)row.Click+=(s,e)=>perform();
        return row;
    }
    public static ToolStripMenuItem Group(string title,string value,string symbol){
        var group=Row(title,symbol,null,value);group.DropDownDirection=ToolStripDropDownDirection.Left;return group;
    }
    readonly float scale;
    readonly Font normal,small,titleFont;
    readonly MenuPaint paint;
    readonly bool native=SystemInformation.HighContrast;
    readonly Rectangle area;
    int P(int n){return (int)Math.Round(scale*n);}
    Font Face(float px,FontStyle style){return new Font("Microsoft YaHei UI",px*scale,style,GraphicsUnit.Pixel);}
    internal DockTheme Theme {get;private set;}
    public TideMenu(Rectangle work,float factor,int count,DockTheme current=null){
        Theme=current??DockTheme.Day;
        area=work;
        scale=Math.Min(factor,Math.Min((work.Height-36)/548f,(work.Width-26)/336f));
        normal=Face(14.5f,FontStyle.Regular);small=Face(13f,FontStyle.Regular);titleFont=Face(17f,FontStyle.Bold);
        paint=new MenuPaint(this);
        string screens=Screen.AllScreens.Length==2?"双屏同步":Screen.AllScreens.Length+" 块屏幕";
        var header=Row("潮汐 Dock","brand",null,count+" 个图标   ·   "+screens);
        header.Enabled=false;
        Items.Add(header);
    }
    protected override void Dispose(bool disposing){
        base.Dispose(disposing);
        if(disposing){normal.Dispose();small.Dispose();titleFont.Dispose();}
    }
    static string Key(ToolStripItem it){
        var d=it.Tag as Detail;return d==null?null:d.Symbol;
    }
    void Style(ToolStripDropDown strip,bool main){
        strip.Font=normal;
        if(native){
            strip.RenderMode=ToolStripRenderMode.System;
        }else{
            var popup=strip as ToolStripDropDownMenu;
            if(popup!=null){popup.ShowImageMargin=false;popup.ShowCheckMargin=false;}
            strip.Renderer=paint;strip.BackColor=Theme.Surface;
            strip.ForeColor=Theme.Ink;
            strip.Padding=new Padding(P(6),P(main?4:7),P(6),P(7));
            strip.SizeChanged+=RoundCorners;
        }
        int width=P(main?306:224);
        if(!main){
            foreach(ToolStripItem row in strip.Items){
                var font=row.Enabled?normal:small;
                int length=TextRenderer.MeasureText(row.Text,font,new Size(5000,5000),TextFormatFlags.NoPadding|TextFormatFlags.SingleLine).Width;
                width=Math.Max(width,Math.Min(P(340),length+P(row.Enabled?72:36)));
            }
        }
        if(!native){
            strip.MinimumSize=new Size(width+P(14),0);
            strip.MaximumSize=new Size(width+P(14),0);
        }
        int index=0;
        foreach(ToolStripItem row in strip.Items){
            if(!native){
                int height=row is ToolStripSeparator?13:Key(row)=="brand"?66:!row.Enabled?31:main?38:36;
                row.AutoSize=false;row.Margin=new Padding(0,index==0?P(4):0,0,index==strip.Items.Count-1?P(5):0);row.Padding=Padding.Empty;index++;
                row.Size=new Size(width+P(12),P(height));
            }
            var parent=row as ToolStripMenuItem;
            if(parent!=null&&parent.HasDropDownItems){
                parent.DropDownDirection=ToolStripDropDownDirection.Left;
                Style(parent.DropDown,false);
            }
        }
    }
    internal void Sync(Seaside coast){
        bool changed=Theme!=coast.Theme;
        Theme=coast.Theme;
        foreach(ToolStripItem row in Items){
            var d=row.Tag as Detail;
            if(d==null)continue;
            string value=d.Symbol=="wall"?coast.WallpaperLabel:d.Symbol=="color"?coast.SystemLabel:null;
            if(value!=null&&value!=d.Value){
                d.Value=value;row.Text=d.Title+"   "+value;row.Invalidate();
            }
        }
        if(changed&&!native)Repaint(this);
    }
    void Repaint(ToolStripDropDown strip){
        strip.BackColor=Theme.Surface;strip.ForeColor=Theme.Ink;
        foreach(ToolStripMenuItem row in strip.Items.OfType<ToolStripMenuItem>())
            if(row.HasDropDownItems)Repaint(row.DropDown);
        strip.Invalidate();
    }
    void RoundCorners(object sender,EventArgs e){
        var strip=(ToolStripDropDown)sender;int r=P(strip==this?15:12);
        if(strip.Width<=2*r||strip.Height<=2*r)return;
        using(var path=Art.Round(0,0,strip.Width,strip.Height,r))strip.Region=new Region(path);
    }
    public void ShowAt(Point mouse,int edge){
        SuspendLayout();Style(this,true);ResumeLayout(true);
        var pref=GetPreferredSize(Size.Empty);
        int x=Math.Min(mouse.X-1,edge-P(10));
        int y=Math.Max(area.Top+P(8),Math.Min(mouse.Y-P(89),area.Bottom-pref.Height-P(8)));
        Show(new Point(x,y),ToolStripDropDownDirection.Left);
    }

    sealed class MenuPaint:ToolStripRenderer {
        DockTheme Theme {get{return menu.Theme;}}
        readonly TideMenu menu;
        public MenuPaint(TideMenu menu){this.menu=menu;}
        int P(int n){return menu.P(n);}
        const TextFormatFlags flags=TextFormatFlags.Left|TextFormatFlags.NoPrefix|TextFormatFlags.NoPadding|
            TextFormatFlags.SingleLine|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.PreserveGraphicsTranslateTransform;
        static void Fill(Graphics g,Color c,float x,float y,float w,float h,float r){
            using(var p=Art.Round(x,y,w,h,r))using(var b=new SolidBrush(c))g.FillPath(b,p);
        }
        static void Dot(Graphics g,Color c,float x,float y,float diameter){
            using(var b=new SolidBrush(c))g.FillEllipse(b,x,y,diameter,diameter);
        }
        protected override void OnRenderToolStripBackground(ToolStripRenderEventArgs e){
            using(var b=new SolidBrush(Theme.Surface))e.Graphics.FillRectangle(b,e.AffectedBounds);
        }
        protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e){}
        protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e){}
        protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e){}
        protected override void OnRenderArrow(ToolStripArrowRenderEventArgs e){}
        protected override void OnRenderImageMargin(ToolStripRenderEventArgs e){}
        protected override void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e){
            var y=e.Item.Height/2;
            using(var pen=new Pen(Theme.Rule,Math.Max(1f,menu.scale*.8f)))e.Graphics.DrawLine(pen,P(12),y,e.Item.Width-P(12),y);
        }
        void Head(Graphics g,Detail data,int w,int h){
            g.InterpolationMode=InterpolationMode.HighQualityBicubic;
            g.DrawImage(Portrait,new Rectangle(P(11),(h-P(44))/2,P(44),P(44)));
            TextRenderer.DrawText(g,data.Title,menu.titleFont,new Rectangle(P(67),P(8),w-P(130),P(28)),Theme.Ink,flags);
            TextRenderer.DrawText(g,data.Value,menu.small,new Rectangle(P(67),P(35),w-P(130),P(21)),Theme.Hint,flags);
            var state=g.Save();
            g.TranslateTransform(w-P(66),P(14));g.ScaleTransform(menu.scale,menu.scale);
            using(var pen=new Pen(Theme.Accent,1.45f)){
                pen.StartCap=pen.EndCap=LineCap.Round;
                g.DrawBezier(pen,2,24,15,24,18,15,31,20);
                g.DrawBezier(pen,31,20,40,24,46,24,53,20);
                pen.Color=Theme.Wave;
                g.DrawBezier(pen,9,31,23,31,26,24,39,28);
                g.DrawBezier(pen,39,28,43,29,46,30,49,29);
            }
            using(var b=new SolidBrush(Theme.Accent)){
                using(var p=new GraphicsPath()){
                    p.AddBezier(37,0,38,6,39,7,45,8);p.AddBezier(45,8,39,9,38,10,37,16);
                    p.AddBezier(37,16,36,10,35,9,29,8);p.AddBezier(29,8,35,7,36,6,37,0);
                    g.FillPath(b,p);
                }
                g.FillEllipse(b,18,9,2.6f,2.6f);
            }
            g.Restore(state);
        }
        protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e){
            var g=e.Graphics;var state=g.Save();
            try{
                g.SmoothingMode=SmoothingMode.AntiAlias;
                g.TranslateTransform(P(6),0);
                DrawRow(g,(ToolStripMenuItem)e.Item);
            }finally{g.Restore(state);}
        }
        void DrawRow(Graphics g,ToolStripMenuItem row){
            var d=row.Tag as Detail;
            int w=row.Width-P(12),h=row.Height,cy=h/2;
            string symbol=d==null?null:d.Symbol;
            if(symbol=="brand"){Head(g,d,w,h);return;}
            bool selected=row.Enabled&&(row.Selected||row.Pressed||(row.HasDropDownItems&&row.DropDown.Visible));
            bool remove=symbol=="remove";
            Color fg=remove?Theme.Danger:Theme.Ink;
            Color mark=remove?Theme.Danger:selected?Theme.Accent:Theme.Mark;
            if(selected)Fill(g,remove?Theme.DangerHover:row.Pressed?Theme.Pressed:Theme.Hover,P(1),P(1),w-P(2),h-P(2),P(8));
            int left=P(42),right=w-P(13);
            if(!row.Enabled){left=P(13);fg=Theme.Hint;}
            else if(d!=null&&d.Tile!=null){
                g.InterpolationMode=InterpolationMode.HighQualityBicubic;
                g.DrawImage(d.Tile,new Rectangle(P(10),cy-P(11),P(22),P(22)));
            }else if(symbol!=null)Symbol(g,symbol,P(11),cy-P(10),P(20),mark);
            else{
                left=P(35);
                if(row.Checked){Symbol(g,"check",P(10),cy-P(9),P(18),Theme.Accent);fg=Theme.Accent;}
                else if(!row.Owner.Items.OfType<ToolStripMenuItem>().Any(i=>i.Checked))left=P(15);
            }
            if(row.HasDropDownItems){
                Symbol(g,"chevron",w-P(26),cy-P(8),P(16),selected?Theme.Accent:Theme.Hint);
                right=w-P(33);
            }
            if(symbol=="smart"){
                int x=w-P(46);
                Fill(g,row.Checked?Theme.Accent:Theme.Off,x,cy-P(9),P(34),P(18),P(9));
                Dot(g,row.Checked?Theme.Surface:Color.White,x+P(row.Checked?19:3),cy-P(6),P(12));
                right=x-P(9);
            }
            string label=d==null?row.Text.Replace("&&","&"):d.Title;
            Font font=row.Enabled?menu.normal:menu.small;
            if(d!=null&&!String.IsNullOrEmpty(d.Value)){
                int len=TextRenderer.MeasureText(g,label,font,new Size(5000,5000),TextFormatFlags.NoPrefix|TextFormatFlags.NoPadding|TextFormatFlags.SingleLine).Width;
                int x=left+len+P(10);
                if(right>x)TextRenderer.DrawText(g,d.Value,menu.small,new Rectangle(x,0,right-x,h),selected?Theme.Accent:Theme.Hint,flags|TextFormatFlags.Right);
                right=x-P(7);
            }
            TextRenderer.DrawText(g,label,font,new Rectangle(left,0,Math.Max(P(10),right-left),h),fg,flags);
        }
        static void Symbol(Graphics g,string id,int x,int y,int size,Color color){
            var state=g.Save();g.TranslateTransform(x,y);g.ScaleTransform(size/24f,size/24f);
            using(var p=new Pen(color,1.8f)){
                p.StartCap=p.EndCap=LineCap.Round;p.LineJoin=LineJoin.Round;
                switch(id){
                    case "manage":
                        foreach(int xx in new[]{3,14})foreach(int yy in new[]{3,14})
                            using(var box=Art.Round(xx,yy,7,7,1.7f))g.DrawPath(p,box);
                        break;
                    case "remove":
                        g.DrawEllipse(p,3,3,18,18);g.DrawLine(p,8,12,16,12);break;
                    case "again":
                        using(var box=Art.Round(3,6,15,15,3))g.DrawPath(p,box);
                        g.DrawLines(p,new[]{new Point(7,3),new Point(19,3),new Point(21,5),new Point(21,16)});
                        g.DrawLine(p,10.5f,10,10.5f,17);g.DrawLine(p,7,13.5f,14,13.5f);break;
                    case "wall":
                        using(var box=Art.Round(2,4,20,16,3))g.DrawPath(p,box);
                        g.DrawEllipse(p,6,7,3,3);g.DrawLines(p,new[]{new Point(3,17),new Point(8,13),new Point(11,16),new Point(16,10),new Point(22,16)});break;
                    case "pin":
                        using(var pin=new GraphicsPath()){
                            pin.AddArc(4,2,16,16,180,180);pin.AddBezier(20,10,20,14,15,20,12,22);pin.AddBezier(12,22,9,20,4,14,4,10);g.DrawPath(p,pin);
                        }
                        g.DrawEllipse(p,9,7,6,6);break;
                    case "color":
                        using(var path=new GraphicsPath()){
                            path.AddBezier(12,2,6,2,2,6,2,12);path.AddBezier(2,12,2,18,6,22,11,22);
                            path.AddBezier(11,22,16,22,10,15,16,15);path.AddBezier(16,15,21,15,22,14,22,11);
                            path.AddBezier(22,11,22,6,18,2,12,2);g.DrawPath(p,path);
                        }
                        Dot(g,color,5.2f,10.7f,2.7f);Dot(g,color,8,6.1f,2.7f);Dot(g,color,13.3f,5.3f,2.7f);Dot(g,color,16.8f,9.2f,2.7f);break;
                    case "eye":case "hide":
                        using(var eye=new GraphicsPath()){
                            eye.AddBezier(1.5f,12,7,2,17,2,22.5f,12);eye.AddBezier(22.5f,12,17,22,7,22,1.5f,12);g.DrawPath(p,eye);
                        }
                        g.DrawEllipse(p,9,9,6,6);
                        if(id=="hide")g.DrawLine(p,3,3,21,21);break;
                    case "smart":
                        using(var box=Art.Round(2,4,20,16,3))g.DrawPath(p,box);
                        g.DrawLine(p,16,4,16,20);g.DrawLines(p,new[]{new Point(8,9),new Point(11,12),new Point(8,15)});break;
                    case "screens":
                        using(var box=Art.Round(2,4,15,12,2))g.DrawPath(p,box);
                        g.DrawLines(p,new[]{new Point(20,8),new Point(22,8),new Point(22,19),new Point(12,19),new Point(12,17)});
                        g.DrawLine(p,7,16,7,20);g.DrawLine(p,4,20,10,20);break;
                    case "power":g.DrawArc(p,3.5f,3.5f,17,17,-58,296);g.DrawLine(p,12,2,12,11);break;
                    case "check":p.Width=2.6f;g.DrawLines(p,new[]{new Point(4,12),new Point(10,18),new Point(20,6)});break;
                    case "chevron":p.Width=2.1f;g.DrawLines(p,new[]{new Point(9,5),new Point(16,12),new Point(9,19)});break;
                }
            }
            g.Restore(state);
        }
    }
}
