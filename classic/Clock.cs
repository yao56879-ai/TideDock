using System;
using System.Windows.Forms;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Globalization;

sealed class DesktopClock : Form {
    readonly Rectangle area;
    readonly Rectangle ink;
    readonly float scale;
    readonly Bitmap layer;
    string shown="";
    public static Rectangle Placement(Rectangle work,int n,out float factor) {
        // Use the same scale and top offset on monitors of equal pixel width.
        factor=Math.Min(work.Width/1920f,work.Height/1000f);
        int width=2*(int)Math.Round(315*factor),height=(int)Math.Ceiling(236*factor);
        return new Rectangle(work.Left+(work.Width-width)/2,work.Top+(int)Math.Round(106*factor),width,height);
    }
    public DesktopClock(Rectangle work,int n) {
        area=Placement(work,n,out scale);
        ink=new Rectangle(area.X+(int)(84*scale),area.Y+(int)(10*scale),
            (int)Math.Ceiling(462*scale),(int)Math.Ceiling(206*scale));
        layer=new Bitmap(area.Width,area.Height,PixelFormat.Format32bppPArgb);
        StartPosition=FormStartPosition.Manual;FormBorderStyle=FormBorderStyle.None;
        AutoScaleMode=AutoScaleMode.None;ShowInTaskbar=false;TopMost=false;
        Text="潮汐 桌面时钟 "+n;Bounds=area;
    }
    protected override bool ShowWithoutActivation {get{return true;}}
    protected override CreateParams CreateParams {get{var p=base.CreateParams;p.ExStyle|=0x80000|0x20|0x80|0x8000000;return p;}}
    protected override void Dispose(bool disposing){if(disposing)layer.Dispose();base.Dispose(disposing);}
    public void Sync(){
        if(IsDisposed)return;
        bool clear=Win.ClearDesktop(ink,IsHandleCreated?Handle:IntPtr.Zero);
        if(!clear){if(Visible)Hide();return;}
        var t=DateTime.Now;string value=t.ToString("yyyyMMddHHmm");
        if(!Visible || shown!=value){
            Draw(layer,scale,t);shown=value;
            if(!Visible){
                Show();
                Win.SetWindowPos(Handle,IntPtr.Zero,area.X,area.Y,area.Width,area.Height,0x10);
            }
            Win.Present(Handle,layer,area.Location);
        }
    }
    static void DateLine(Graphics g,DateTime t,Brush fill) {
        var zh=CultureInfo.GetCultureInfo("zh-CN");
        string date=t.ToString("M月d日",zh),week=t.ToString("dddd",zh);
        using(var font=new FontFamily("Microsoft YaHei UI"))
        using(var row=new GraphicsPath()){
            row.AddString(date,font,0,26,PointF.Empty,StringFormat.GenericTypographic);
            var bounds=row.GetBounds();
            using(var move=new Matrix()){
                move.Translate(-24-bounds.Right,32-bounds.Top-bounds.Height/2);
                row.Transform(move);
            }
            float spacing=Math.Max(30,Math.Min(34,(bounds.Width-25)/(week.Length-1)));
            float inset=36.5f+(bounds.Width-25-(week.Length-1)*spacing)*.5f;
            for(int i=0;i<week.Length;i++){
                using(var ch=new GraphicsPath())
                using(var move=new Matrix()){
                    ch.AddString(week.Substring(i,1),font,0,26,PointF.Empty,StringFormat.GenericTypographic);
                    var box=ch.GetBounds();
                    move.Translate(inset+spacing*i-box.Left-box.Width/2,32-box.Top-box.Height/2);
                    ch.Transform(move);row.AddPath(ch,false);
                }
            }
            using(var shadow=new SolidBrush(Color.FromArgb(68,44,19,51))){
                g.TranslateTransform(0,1.5f);g.FillPath(shadow,row);g.TranslateTransform(0,-1.5f);
            }
            g.FillPath(fill,row);
        }
        using(var star=new GraphicsPath())
        using(var gold=new SolidBrush(Color.FromArgb(255,213,146))){
            star.AddBezier(0,22,1,29,2,31,9,32);
            star.AddBezier(9,32,2,33,1,35,0,42);
            star.AddBezier(0,42,-1,35,-2,33,-9,32);
            star.AddBezier(-9,32,-2,31,-1,29,0,22);
            g.FillPath(gold,star);
        }
    }
    // Monoline figures on an identical baseline, with rounded terminals.
    static GraphicsPath Figure(char c) {
        var p=new GraphicsPath();
        switch(c){
        case '0':
            p.AddBezier(-36,0,-36,-38,-22,-56,0,-56);
            p.AddBezier(0,-56,22,-56,36,-38,36,0);
            p.AddBezier(36,0,36,38,22,56,0,56);
            p.AddBezier(0,56,-22,56,-36,38,-36,0);p.CloseFigure();break;
        case '1':
            p.AddLine(-24,-34,6,-56);p.AddLine(6,-56,6,56);break;
        case '2':
            p.AddBezier(-34,-27,-30,-64,30,-68,33,-31);
            p.AddBezier(33,-31,36,-7,7,12,-35,55);
            p.AddLine(-35,55,36,55);break;
        case '3':
            p.AddBezier(-32,-31,-28,-65,30,-64,31,-31);
            p.AddBezier(31,-31,32,-12,16,-3,-3,-3);
            p.AddBezier(-3,-3,19,-3,36,5,36,25);
            p.AddBezier(36,25,36,64,-27,67,-35,31);break;
        case '4':
            p.AddLines(new[]{new Point(20,56),new Point(20,-55),new Point(14,-55),new Point(-39,20),new Point(39,20)});break;
        case '5':
            p.AddLines(new[]{new Point(31,-55),new Point(-26,-55),new Point(-31,0)});
            p.AddBezier(-31,0,-9,-30,35,-15,35,19);
            p.AddBezier(35,19,35,61,-20,70,-34,33);break;
        case '6':
        case '9':
            p.AddBezier(31,-35,19,-66,-40,-75,-36,13);
            p.AddBezier(-36,13,-35,41,-20,56,1,56);
            p.AddBezier(1,56,21,56,36,40,36,20);
            p.AddBezier(36,20,36,0,21,-16,1,-16);
            p.AddBezier(1,-16,-18,-16,-35,-1,-36,16);
            if(c=='9')using(var flip=new Matrix()){flip.Rotate(180);p.Transform(flip);}
            break;
        case '7':
            p.AddLine(-37,-55,36,-55);p.AddLine(36,-55,-17,56);break;
        case '8':
            p.AddEllipse(-31,-56,62,52);p.AddEllipse(-36,-4,72,60);break;
        }
        return p;
    }
    public static void Draw(Bitmap b,float scale,DateTime time) {
        using(var g=Graphics.FromImage(b))
        using(var ivory=new SolidBrush(Color.FromArgb(255,249,235))){
            g.Clear(Color.Transparent);
            g.SmoothingMode=SmoothingMode.AntiAlias;g.PixelOffsetMode=PixelOffsetMode.HighQuality;
            g.TranslateTransform(b.Width/2f,0);g.ScaleTransform(scale,scale);
            DateLine(g,time,ivory);
            string digits=time.ToString("HHmm",CultureInfo.InvariantCulture);
            using(var figures=new GraphicsPath()){
                float[] positions={-174,-73,73,174};
                for(int i=0;i<4;i++){
                    using(var p=Figure(digits[i]))
                    using(var m=new Matrix()){
                        m.Translate(positions[i],143);p.Transform(m);figures.AddPath(p,false);
                    }
                }
                using(var pen=new Pen(ivory,14.5f)){
                    pen.StartCap=pen.EndCap=LineCap.Round;pen.LineJoin=LineJoin.Round;
                    g.TranslateTransform(0,2.5f);
                    for(int i=0;i<4;i++){
                        pen.Width=15+2*i;pen.Color=Color.FromArgb(15,47,17,46);g.DrawPath(pen,figures);
                    }
                    g.TranslateTransform(0,-2.5f);
                    pen.Width=14.5f;pen.Color=ivory.Color;g.DrawPath(pen,figures);
                }
                foreach(int y in new[]{118,168})g.FillEllipse(ivory,-9,y-9,18,18);
            }
        }
    }
}
