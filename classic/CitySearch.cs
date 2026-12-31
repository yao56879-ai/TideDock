using System;
using System.Drawing;
using System.Windows.Forms;

sealed class CitySearch:Form {
    public CoastCity Chosen;
    readonly TextBox nameBox=new TextBox();
    readonly ListBox cities=new ListBox();
    readonly Label note=new Label();
    readonly Button search=new Button(),use=new Button();
    public CitySearch(Rectangle area,float factor){
        Text="潮汐 · 天气城市";Icon=TideMenu.AppIcon;FormBorderStyle=FormBorderStyle.FixedDialog;
        MaximizeBox=MinimizeBox=false;StartPosition=FormStartPosition.Manual;
        ShowInTaskbar=false;TopMost=true;AutoScaleMode=AutoScaleMode.None;
        float scale=Math.Min(factor,Math.Min(area.Width/474f,area.Height/465f));
        Func<int,int> px=v=>(int)Math.Round(scale*v);
        ClientSize=new Size(px(431),px(386));
        Location=new Point(area.Left+(area.Width-Width)/2,area.Top+(area.Height-Height)/2);
        Font=new Font("Microsoft YaHei UI",px(14),FontStyle.Regular,GraphicsUnit.Pixel);
        BackColor=Art.C("2A2139");ForeColor=Art.C("FFF6EC");
        Action<Control,int,int,int,int> add=(c,x,y,w,h)=>{c.SetBounds(px(x),px(y),px(w),px(h));Controls.Add(c);};
        var title=new Label{Text="选择天气城市",Font=new Font(Font.FontFamily,px(20),FontStyle.Bold,GraphicsUnit.Pixel)};
        add(title,22,17,355,39);
        nameBox.MaxLength=48;nameBox.BackColor=Art.C("FFF7F1");nameBox.ForeColor=Art.C("292034");
        nameBox.Font=new Font(Font.FontFamily,px(16),FontStyle.Regular,GraphicsUnit.Pixel);
        add(nameBox,23,61,290,32);
        search.Text="搜索";use.Text="使用此城市";use.Enabled=false;
        foreach(var b in new[]{search,use}){b.FlatStyle=FlatStyle.Flat;b.FlatAppearance.BorderSize=0;b.BackColor=Art.C("F8CA9D");b.ForeColor=Art.C("311E36");b.Cursor=Cursors.Hand;}
        add(search,322,59,86,32);
        note.Text="输入地名，按省份或地区选择。";note.ForeColor=Art.C("E8CDDA");add(note,22,103,390,25);
        cities.BorderStyle=BorderStyle.None;cities.BackColor=Art.C("40304D");cities.ForeColor=ForeColor;
        cities.IntegralHeight=false;cities.ItemHeight=px(28);cities.DrawMode=DrawMode.OwnerDrawFixed;
        cities.DrawItem+=(s,e)=>{
            if(e.Index<0)return;
            bool selected=(e.State&DrawItemState.Selected)!=0;
            using(var br=new SolidBrush(selected?Art.C("77516C"):cities.BackColor))e.Graphics.FillRectangle(br,e.Bounds);
            var b=e.Bounds;b.X+=px(7);b.Width-=px(14);
            TextRenderer.DrawText(e.Graphics,cities.Items[e.Index].ToString(),Font,b,selected?Art.C("FFE2BA"):ForeColor,TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.NoPrefix);
        };
        add(cities,23,132,385,169);
        var fine=new Label{Text="城市天气由 Open-Meteo 提供\n仅使用城市级位置",ForeColor=Art.C("DBBED1")};
        fine.Font=new Font(Font.FontFamily,px(12),FontStyle.Regular,GraphicsUnit.Pixel);
        add(fine,22,325,255,46);add(use,289,322,119,39);
        AcceptButton=search;
        cities.SelectedIndexChanged+=(s,e)=>{use.Enabled=cities.SelectedItem!=null;AcceptButton=use.Enabled?use:search;};
        nameBox.TextChanged+=(s,e)=>{cities.Items.Clear();use.Enabled=false;AcceptButton=search;};
        search.Click+=(s,e)=>Search();
        use.Click+=(s,e)=>Choose();cities.DoubleClick+=(s,e)=>Choose();
        Shown+=(s,e)=>nameBox.Focus();
    }
    void Choose(){
        Chosen=cities.SelectedItem as CoastCity;
        if(Chosen!=null)DialogResult=DialogResult.OK;
    }
    async void Search(){
        string query=nameBox.Text.Trim();
        if(query.Length==0){nameBox.Focus();return;}
        search.Enabled=false;nameBox.ReadOnly=true;cities.Items.Clear();use.Enabled=false;
        note.Text="正在查找城市…";
        try{
            var results=await WeatherService.Find(query);
            if(IsDisposed)return;
            foreach(var hit in results)cities.Items.Add(hit);
            note.Text=results.Count==0?"未找到该地名，可以试试市名或拼音。":"请选择匹配的城市。";
            if(results.Count>0){cities.SelectedIndex=0;cities.Focus();}
        }catch{if(!IsDisposed)note.Text="暂时连不上地名服务，当前城市已保留。";}
        finally{if(!IsDisposed){search.Enabled=true;nameBox.ReadOnly=false;}}
    }
    protected override bool ProcessCmdKey(ref Message msg, Keys key){
        if(key==Keys.Escape){DialogResult=DialogResult.Cancel;return true;}
        return base.ProcessCmdKey(ref msg,key);
    }
}
