using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Collections.Generic;

sealed class Lens {
    public const float Base=50,Gap=11,Split=16,Pad=12,Glass=76;
    public const float Inset=11,Line=Inset+13,PanelWidth=300;
    public readonly float RestWidth,Width;
    public float[] Centers,Sizes,Unscaled;
    public float BarWidth,Zoom,Progress=1;
    public int Hot=-1;
    public List<DockItem> Items;
    public DockTheme Theme=DockTheme.Day;
    public Lens(List<DockItem> items){
        Items=items; int n=items.Count;
        Centers=new float[n];Sizes=new float[n];Unscaled=new float[n];
        float x=Pad;
        for(int i=0;i<n;i++){if(items[i].Split)x+=Split;Unscaled[i]=x+Base/2;x+=Base+Gap;}
        RestWidth=x-Gap+Pad; Width=RestWidth+160;
        for(int i=0;i<n;i++)Unscaled[i]-=RestWidth/2;
        Arrange(0,0);
    }
    float At(float x,float mag){
        float total=RestWidth;
        for(int i=0;i<Sizes.Length;i++){
            double distance=Math.Abs(Unscaled[i]-x)/146.0;
            Sizes[i]=Base+(distance>=1?0:(float)(20.5*mag*(1+Math.Cos(distance*Math.PI))));
            total+=Sizes[i]-Base;
        }
        BarWidth=total;
        float cursor=-total/2+Pad,delta=0;
        for(int i=0;i<Sizes.Length;i++){
            if(Items[i].Split)cursor+=Split;
            Centers[i]=cursor+Sizes[i]/2;
            cursor+=Sizes[i]+Gap;
            if(i==0 && x<Unscaled[i])delta=Centers[i]+x-Unscaled[i];
            else if(x>=Unscaled[i])delta=Centers[i]+x-Unscaled[i];
            else if(i>0 && x>=Unscaled[i-1])delta=Centers[i-1]+(x-Unscaled[i-1])*(Centers[i]-Centers[i-1])/(Unscaled[i]-Unscaled[i-1]);
        }
        return delta;
    }
    public void Arrange(float mouse,float amount){
        Zoom=amount;
        if(amount<.001){At(0,0);return;}
        float lo=-Width/2,hi=Width/2;
        for(int i=0;i<14;i++){float mid=(lo+hi)/2;if(At(mid,amount)<mouse)lo=mid;else hi=mid;}
        At((lo+hi)/2,amount);
    }

    public int Hit(float along,float across){
        if(Progress<.82f || across<Inset || across>Line+103)return -1;
        for(int i=0;i<Sizes.Length;i++){
            if(Math.Abs(along-Centers[i])<=Sizes[i]/2+Gap/2 &&
                across<=Math.Max(Inset+Glass,Line+Sizes[i]+6))return i;
        }
        return -1;
    }
    public bool Inside(float along,float across){
        return (Math.Abs(along)<BarWidth/2+2 && across>=Inset-1 && across<=Inset+Glass)||Hit(along,across)>=0;
    }
    public Size PixelSize(float dpi){return new Size((int)Math.Ceiling(PanelWidth*dpi),(int)Math.Ceiling(Width*dpi));}
    public static float Scale(float factor,Rectangle area,float length){
        return Math.Min(factor,Math.Min((area.Height-28)/length,area.Height*.728f/(length-160)));
    }
    public static Point Origin(Rectangle area,Size size){
        return new Point(area.Right-size.Width,area.Top+(area.Height-size.Height)/2);
    }
    public static float Across(Point mouse,Point origin,Size size,float scale){
        return (origin.X+size.Width-mouse.X)/scale;
    }
    static void Stroke(Graphics g,GraphicsPath path,Color c,float width){
        using(var pen=new Pen(c,width))g.DrawPath(pen,path);
    }
    public void Draw(Bitmap buffer,float dpi,int down) {
        using(var g=Graphics.FromImage(buffer)){
            g.Clear(Color.Transparent);
            g.SmoothingMode=SmoothingMode.AntiAlias;g.PixelOffsetMode=PixelOffsetMode.HighQuality;
            g.InterpolationMode=Zoom>0 && Zoom<1 ? InterpolationMode.Bilinear : InterpolationMode.HighQualityBilinear;
            g.TextRenderingHint=TextRenderingHint.AntiAliasGridFit;
            g.TranslateTransform(buffer.Width,buffer.Height/2f);g.ScaleTransform(dpi,dpi);
            if(Progress<.999f){
                float h=84+24*Progress;
                using(var b=new SolidBrush(Color.FromArgb((int)(195*(1-Progress)),Theme.Accent)))
                using(var p=Art.Round(-7,-h/2-1,5,h+2,2.5f))g.FillPath(b,p);
                using(var b=new SolidBrush(Color.FromArgb((int)(242*(1-Progress)),Theme.Surface)))
                using(var p=Art.Round(-6,-h/2,3,h,1.5f))g.FillPath(b,p);
                if(Progress<.002f)return;
                g.SetClip(new RectangleF(-PanelWidth,-Width/2,PanelWidth-8,Width));
            }
            g.TranslateTransform((Inset+Glass+11)*(1-Progress),0);
            float left=-Inset-Glass,top=-BarWidth/2;
            for(int i=1;i<=8;i++){
                using(var p=Art.Round(left-i+1,top-i+3,Glass+2*i,BarWidth+2*i,25+i))
                using(var b=new SolidBrush(Color.FromArgb(5+(9-i),2,10,22)))g.FillPath(b,p);
            }
            using(var p=Art.Round(left,top,Glass,BarWidth,25)){
                using(var brush=new LinearGradientBrush(new RectangleF(left-1,top-1,Glass+2,BarWidth+2),Theme.GlassTop,Theme.GlassBottom,89f))
                    g.FillPath(brush,p);
                Stroke(g,p,Color.FromArgb(168,Theme.Edge),1.2f);
                using(var inner=Art.Round(left+1,top+1,Glass-2,BarWidth-2,24))
                    Stroke(g,inner,Color.FromArgb(55,Theme.Edge),1.1f);
            }
            for(int i=0;i<Items.Count;i++){
                var item=Items[i];
                float cy=Centers[i],size=Sizes[i];
                if(item.Split){
                    float dy=cy-size/2-(Gap+Split)/2;
                    using(var line=new Pen(Color.FromArgb(109,Theme.Mark),1.1f))g.DrawLine(line,left+14,dy,left+Glass-14,dy);
                }
                if(down==i)size*=.91f;
                float x=-Line-(Sizes[i]-Base)*.10f-(Sizes[i]+size)*.5f;
                using(var p=Art.Round(x+size*.033f,cy-size*.418f,size*.934f,size*.932f,size*.24f))
                using(var b=new SolidBrush(Color.FromArgb(64,2,7,19)))g.FillPath(b,p);
                g.DrawImage(item.Tile,new RectangleF(x,cy-size/2,size,size));
                if(item.OpenWindow!=IntPtr.Zero) {
                    using(var b=new SolidBrush(Theme.Accent))g.FillEllipse(b,left+Glass-8.8f,cy-2.15f,4.3f,4.3f);
                }
            }
            if(Hot>=0&&Zoom>.5f&&Progress>.98f){
                var label=Items[Hot].Label;
                using(var f=new Font("Microsoft YaHei UI",13f,FontStyle.Regular,GraphicsUnit.Pixel))
                using(var fmt=new StringFormat{Alignment=StringAlignment.Center,LineAlignment=StringAlignment.Center,Trimming=StringTrimming.EllipsisCharacter,FormatFlags=StringFormatFlags.NoWrap}){
                    float w=Math.Min(PanelWidth-Line-Sizes[Hot]-20,g.MeasureString(label,f).Width+20),h=31,x=-Line-Sizes[Hot]-15-w,y=Centers[Hot]-h/2;
                    using(var p=Art.Round(x,y,w,h,10))
                    using(var b=new SolidBrush(Color.FromArgb(249,Theme.Surface))){
                        g.FillPath(b,p);Stroke(g,p,Color.FromArgb(180,Theme.Rule),1);
                    }
                    using(var text=new SolidBrush(Theme.Ink))g.DrawString(label,f,text,new RectangleF(x+4,y,w-8,h),fmt);
                }
            }
        }
    }
}
