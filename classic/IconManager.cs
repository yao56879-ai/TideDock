using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Linq;
using System.Runtime.InteropServices;
using System.Windows.Forms;

// The editor only changes its own working copy. The two displays switch together after Save.
sealed partial class IconManager : Form {
    static readonly Color Paper=Art.C("FCF9F6"), Ink=Art.C("302538"), Quiet=Art.C("726777"),
        Rail=Art.C("33283F"), RailText=Art.C("FAF3F4"), Peach=Art.C("FFD0A6"),
        Soft=Art.C("F0E9E7"), Line=Art.C("E5DAD8"), Plum=Art.C("674363"), Red=Art.C("B23F43");
    readonly float scale;
    readonly Font titleFont,smallFont,strongFont;
    readonly IconSettings store;
    readonly List<DockLink> draft;
    readonly Dictionary<DockLink,Bitmap> icons=new Dictionary<DockLink,Bitmap>();
    readonly ListBox pins=new ListBox(),available=new ListBox();
    readonly TextBox nameBox=new TextBox(),query=new TextBox();
    readonly PictureBox icon=new PictureBox();
    readonly CheckBox divider=new CheckBox();
    readonly Label count,empty,none,caption,status,editHeading,source,matchCount;
    readonly Button up,down,remove,replace,pickIcon,clearIcon,fromFile,save;
    List<DockLink> catalog;
    bool busy,replacing,loading=true;
    int P(int n){return (int)Math.Round(n*scale);}
    Font Face(int size,bool bold){return new Font("Microsoft YaHei UI",P(size),bold?FontStyle.Bold:FontStyle.Regular,GraphicsUnit.Pixel);}
    T Place<T>(T c,int x,int y,int w,int h) where T:Control {
        c.SetBounds(P(x),P(y),P(w),P(h));Controls.Add(c);return c;
    }
    Label TextAt(string text,int x,int y,int w,int h,Color color,Font font,bool right=false){
        var l=new Label{Text=text,ForeColor=color,Font=font,UseMnemonic=false,BackColor=x<300?Rail:Paper,
            AutoEllipsis=true,TextAlign=right?ContentAlignment.MiddleRight:ContentAlignment.MiddleLeft};
        return Place(l,x,y,w,h);
    }
    sealed class SoftButton:Button {
        bool over,pressed;
        protected override void OnMouseEnter(EventArgs e){base.OnMouseEnter(e);over=true;Invalidate();}
        protected override void OnMouseLeave(EventArgs e){base.OnMouseLeave(e);over=pressed=false;Invalidate();}
        protected override void OnMouseDown(MouseEventArgs e){base.OnMouseDown(e);pressed=e.Button==MouseButtons.Left;Invalidate();}
        protected override void OnMouseUp(MouseEventArgs e){base.OnMouseUp(e);pressed=false;Invalidate();}
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.SmoothingMode=SmoothingMode.AntiAlias;
            bool dark=BackColor.GetBrightness()<.5f;
            g.Clear(Left<Parent.ClientSize.Width*.33f?Rail:Paper);
            int gap=Math.Max(1,Height/32);
            using(var p=Art.Round(gap,gap,Width-2*gap,Height-2*gap,Height*.2f)){
                using(var b=new SolidBrush(BackColor))g.FillPath(b,p);
                if(Enabled&&(over||pressed))using(var b=new SolidBrush(Color.FromArgb(pressed?51:28,dark?Color.White:Plum)))g.FillPath(b,p);
                if(Focused&&ShowFocusCues)using(var pen=new Pen(dark?Peach:Plum,Math.Max(1,Height/25)))g.DrawPath(pen,p);
            }
            var textColor=Enabled?ForeColor:dark?Art.C("B4A6BC"):Art.C("91838C");
            TextRenderer.DrawText(g,Text,Font,ClientRectangle,textColor,Flags|TextFormatFlags.HorizontalCenter);
        }
    }
    Button Btn(string text,int x,int y,int w,Color bg,Color fg,Action action){
        var b=new SoftButton{Text=text,BackColor=bg,ForeColor=fg,FlatStyle=FlatStyle.Flat,
            Cursor=Cursors.Hand,UseVisualStyleBackColor=false,UseMnemonic=false};
        b.FlatAppearance.BorderSize=0;b.Click+=(s,e)=>action();
        return Place(b,x,y,w,38);
    }
    [DllImport("uxtheme.dll",CharSet=CharSet.Unicode)]
    static extern int SetWindowTheme(IntPtr h,string theme,string id);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]
    static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,string v);
    void Input(TextBox box,int x,int y,int w,string cue){
        box.BorderStyle=BorderStyle.None;box.BackColor=Color.White;box.ForeColor=Ink;box.AccessibleName=cue;box.MaxLength=80;
        Place(box,x+12,y+9,w-24,24);
        box.HandleCreated+=(s,e)=>SendMessage(box.Handle,0x1501,(IntPtr)1,cue);
        box.GotFocus+=(s,e)=>Invalidate();box.LostFocus+=(s,e)=>Invalidate();
    }
    void ListStyle(ListBox box,int x,int y,int w,int height,int row,bool pinned){
        box.BorderStyle=BorderStyle.None;box.IntegralHeight=false;box.DrawMode=DrawMode.OwnerDrawFixed;
        box.BackColor=pinned?Rail:Paper;box.ForeColor=pinned?RailText:Ink;
        box.ItemHeight=P(row);box.DrawItem+=PaintRow;box.AccessibleName=pinned?"侧栏图标，按 Alt 加上下键排序":"可添加的应用，按回车选择";
        Place(box,x,y,w,height);
    }
    public IconManager(Rectangle area,float factor,IconSettings settings,List<DockLink> original,int selected,bool drop){
        store=settings;draft=DockCatalog.Copy(original);catalog=DockCatalog.Defaults();
        scale=Math.Min(factor,Math.Min((area.Width-36)/896f,(area.Height-74)/666f));
        SuspendLayout();AutoScaleMode=AutoScaleMode.None;
        Text="潮汐 Dock · 管理图标";FormBorderStyle=FormBorderStyle.FixedDialog;
        StartPosition=FormStartPosition.Manual;MaximizeBox=MinimizeBox=false;ShowIcon=true;Icon=TideMenu.AppIcon;
        ClientSize=new Size(P(896),P(666));Location=new Point(area.Left+(area.Width-Width)/2,area.Top+(area.Height-Height)/2);
        DoubleBuffered=true;BackColor=Paper;ForeColor=Ink;Font=Face(14,false);titleFont=Face(21,true);smallFont=Face(13,false);strongFont=Face(14,true);

        TextAt("侧栏图标",21,17,190,34,RailText,titleFont);
        count=TextAt("",207,21,69,28,Peach,strongFont,true);
        TextAt("拖动排序，双屏共用",22,51,255,24,Art.C("DCCBDD"),smallFont);
        ListStyle(pins,11,89,278,484,44,true);
        pins.HandleCreated+=(s,e)=>{if(Environment.OSVersion.Version.Major>=6)SetWindowTheme(pins.Handle,"DarkMode_Explorer",null);};
        empty=TextAt("从右侧选择应用，添加到这里",38,270,244,54,Peach,Font);
        empty.BringToFront();
        var dark=Art.C("51405D");
        up=Btn("上移",19,606,79,dark,RailText,()=>MoveTo(Index-1));
        down=Btn("下移",109,606,79,dark,RailText,()=>MoveTo(Index+1));
        remove=Btn("移除",199,606,82,dark,Art.C("FFBFB6"),RemoveCurrent);

        editHeading=TextAt("编辑图标",328,17,269,35,Ink,titleFont);
        replace=Btn("替换应用",758,18,110,Soft,Plum,ToggleReplace);
        icon.SizeMode=PictureBoxSizeMode.Zoom;icon.BackColor=Paper;Place(icon,331,68,66,66);
        source=TextAt("",415,58,360,28,Quiet,smallFont);
        Input(nameBox,415,87,285,"侧栏显示名称");
        divider.Text="上方加分隔线";divider.FlatStyle=FlatStyle.Standard;divider.UseVisualStyleBackColor=false;divider.BackColor=Paper;
        Place(divider,729,89,141,36);
        pickIcon=Btn("更换图标…",415,135,111,Soft,Plum,ChoosePicture);
        clearIcon=Btn("还原图标",533,135,97,Paper,Quiet,()=>ChangePicture(null));
        none=TextAt("搜索或拖入程序即可添加。保存空列表后，点侧栏的「＋」可以重新添加。",327,58,541,118,Quiet,Font);
        none.BringToFront();

        caption=TextAt("添加应用",328,202,244,34,Ink,titleFont);
        matchCount=TextAt("",567,207,158,25,Quiet,smallFont,true);
        fromFile=Btn("从文件添加…",739,201,129,Soft,Plum,ChooseFile);
        Input(query,328,251,540,"搜索应用名称");
        ListStyle(available,328,301,540,276,46,false);
        empty.AccessibleName="侧栏为空";
        empty.TextAlign=ContentAlignment.MiddleCenter;
        emptyResult=TextAt("",343,358,509,66,Quiet,Font);emptyResult.BringToFront();

        Btn("恢复默认",321,606,93,Paper,Plum,ResetPins);
        status=TextAt("只改侧栏，不卸载软件",425,605,228,40,Quiet,smallFont);
        var cancel=Btn("取消",663,606,88,Soft,Ink,()=>{DialogResult=DialogResult.Cancel;Close();});
        CancelButton=cancel;
        save=Btn("保存",764,606,104,Plum,Color.White,SaveChanges);save.Font=strongFont;
        ConnectActions();
        ReloadPins(selected<0?0:selected);
        FilterApps();
        if(drop&&selected>=0&&selected<draft.Count)RemoveCurrent();
        else if(store.UsedFallback)Notice("原配置有误，已载入备用列表",true);
        ResumeLayout(true);
        Shown+=(s,e)=>{query.Focus();LoadChoices();};
    }
    readonly Label emptyResult;
    void Field(Graphics g,TextBox box,int x,int y,int w){
        using(var path=Art.Round(P(x),P(y),P(w),P(39),P(7)))
        using(var pen=new Pen(box.Focused?Plum:Art.C("DCD1D2"),box.Focused?1.6f*scale:scale)){
            g.FillPath(Brushes.White,path);g.DrawPath(pen,path);
        }
    }
    protected override void OnPaint(PaintEventArgs e){
        base.OnPaint(e);
        if(scale<=0)return;
        Graphics g=e.Graphics;g.SmoothingMode=SmoothingMode.AntiAlias;
        using(var b=new SolidBrush(Rail))g.FillRectangle(b,0,0,P(300),ClientSize.Height);
        using(var line=new Pen(Line,scale)){
            g.DrawLine(line,P(328),P(188),P(868),P(188));
            g.DrawLine(line,P(300),P(590),P(896),P(590));
        }
        if(nameBox.Visible)Field(g,nameBox,415,87,285);
        Field(g,query,328,251,540);
    }
    Bitmap Tile(DockLink l){
        Bitmap image;
        if(!icons.TryGetValue(l,out image)){
            try{image=DockItem.Build(l).Tile;}catch{image=Art.Draw("dock",null);}
            icons[l]=image;
        }
        return image;
    }
    const TextFormatFlags Flags=TextFormatFlags.NoPrefix|TextFormatFlags.EndEllipsis|TextFormatFlags.SingleLine|TextFormatFlags.VerticalCenter;
    void PaintRow(object sender,DrawItemEventArgs e){
        var box=(ListBox)sender;bool pinned=box==pins;
        if(e.Index<0||e.Index>=box.Items.Count)return;
        var item=(DockLink)box.Items[e.Index];var g=e.Graphics;var r=e.Bounds;
        bool selected=(e.State&DrawItemState.Selected)!=0;
        using(var b=new SolidBrush(box.BackColor))g.FillRectangle(b,r);
        g.SmoothingMode=SmoothingMode.AntiAlias;g.InterpolationMode=InterpolationMode.HighQualityBicubic;
        if(selected){
            using(var path=Art.Round(r.X+P(2),r.Y+P(1),r.Width-P(5),r.Height-P(2),P(8)))
            using(var b=new SolidBrush(pinned?Art.C("624A65"):Soft))g.FillPath(b,path);
        }
        if(pinned&&item.Divider&&e.Index>0){
            using(var line=new Pen(Art.C("7B697E"),scale))g.DrawLine(line,r.Left+P(13),r.Top,r.Right-P(14),r.Top);
        }
        int size=P(30);
        g.DrawImage(Tile(item),new Rectangle(r.X+P(12),r.Top+(r.Height-size)/2,size,size));
        Color c=pinned?RailText:Ink;
        var labelBox=new Rectangle(r.X+P(51),r.Y,r.Width-P(pinned?83:143),r.Height);
        TextRenderer.DrawText(g,item.Name,pinned&&selected?strongFont:Font,labelBox,c,Flags);
        if(pinned){
            using(var brush=new SolidBrush(selected?Peach:Art.C("94839B")))
                for(int i=0;i<2;i++)for(int j=-1;j<=1;j++)g.FillEllipse(brush,r.Right-P(23-5*i),r.Top+r.Height/2+P(5*j-1),P(2),P(2));
        }else{
            bool taken=IndexOf(item)>=0;
            var a=new Rectangle(r.Right-P(89),r.Y,P(78),r.Height);
            TextRenderer.DrawText(g,taken?"已添加":replacing?"替换":"＋ 添加",taken?smallFont:strongFont,a,taken?Quiet:Plum,Flags|TextFormatFlags.HorizontalCenter);
            if(!selected)using(var line=new Pen(Line,scale))g.DrawLine(line,r.Left+P(53),r.Bottom-1,r.Right-P(16),r.Bottom-1);
        }
    }
    protected override void Dispose(bool disposing){
        if(disposing){
            icon.Image=null;foreach(var b in icons.Values)b.Dispose();icons.Clear();
            titleFont.Dispose();smallFont.Dispose();strongFont.Dispose();
        }
        base.Dispose(disposing);
    }
}
