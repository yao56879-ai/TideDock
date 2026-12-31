using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Threading;
using System.Windows.Forms;

sealed partial class IconManager {
    int Index{get{return pins.SelectedIndex;}}
    DockLink Current{get{return Index<0||Index>=draft.Count?null:draft[Index];}}
    public List<DockLink> Result{get;private set;}
    public int FocusIndex{get;private set;}
    int IndexOf(DockLink l){return draft.FindIndex(a=>String.Equals(a.Id,l.Id,StringComparison.OrdinalIgnoreCase));}
    void Notice(string text,bool error=false){status.Text=text;status.ForeColor=error?Red:Quiet;}
    void ConnectActions(){
        pins.SelectedIndexChanged+=(s,e)=>{if(!busy){if(replacing)SetReplace(false);EditSelection();}};
        int start=-1;
        pins.MouseDown+=(s,e)=>{start=e.Button==MouseButtons.Left?pins.IndexFromPoint(e.Location):-1;};
        pins.MouseMove+=(s,e)=>{
            int hover=pins.IndexFromPoint(e.Location);
            pins.Cursor=hover>=0&&e.X>pins.ClientSize.Width-P(38)?Cursors.SizeNS:Cursors.Default;
            if(start>=0&&e.Button==MouseButtons.Left&&hover>=0&&hover!=start)pins.Cursor=Cursors.SizeNS;
        };
        pins.MouseUp+=(s,e)=>{
            int to=pins.IndexFromPoint(e.Location);
            if(start>=0&&to>=0&&start!=to)MovePin(start,to);
            start=-1;pins.Cursor=Cursors.Default;
        };
        pins.KeyDown+=(s,e)=>{
            if(e.KeyCode==Keys.Delete)RemoveCurrent();
            else if(e.Alt&&(e.KeyCode==Keys.Up||e.KeyCode==Keys.Down))MoveTo(Index+(e.KeyCode==Keys.Up?-1:1));
            else return;
            e.SuppressKeyPress=true;
        };
        nameBox.TextChanged+=(s,e)=>{
            if(busy||Current==null)return;
            string text=nameBox.Text.Trim();
            Current.Name=text;pins.Invalidate();CheckNames();
        };
        divider.CheckedChanged+=(s,e)=>{if(!busy&&Current!=null){Current.Divider=divider.Checked;pins.Invalidate();}};
        query.TextChanged+=(s,e)=>FilterApps();
        query.KeyDown+=(s,e)=>{
            if((e.KeyCode==Keys.Enter||e.KeyCode==Keys.Down)&&available.Items.Count>0){
                e.SuppressKeyPress=true;
                if(e.KeyCode==Keys.Enter)Pick((DockLink)available.Items[0]);
                else{available.Focus();available.SelectedIndex=0;}
            }
        };
        available.KeyDown+=(s,e)=>{
            if(e.KeyCode==Keys.Enter&&available.SelectedIndex>=0){e.SuppressKeyPress=true;Pick((DockLink)available.SelectedItem);}
        };
        available.MouseMove+=(s,e)=>available.Cursor=e.X>=available.ClientSize.Width-P(95)&&available.IndexFromPoint(e.Location)>=0?Cursors.Hand:Cursors.Default;
        available.MouseUp+=(s,e)=>{
            int i=available.IndexFromPoint(e.Location);
            if(e.Button!=MouseButtons.Left||i<0||i>=available.Items.Count)return;
            bool action=e.X>=available.ClientSize.Width-P(95);
            if((action&&e.Clicks==1)||(!action&&e.Clicks==2))Pick((DockLink)available.Items[i]);
        };
        AllowDrop=true;
        DragEnter+=(s,e)=>{e.Effect=e.Data.GetDataPresent(DataFormats.FileDrop)?DragDropEffects.Copy:DragDropEffects.None;};
        DragDrop+=(s,e)=>AddFiles((string[])e.Data.GetData(DataFormats.FileDrop));
    }
    void CheckNames(){
        bool ok=draft.All(l=>!String.IsNullOrWhiteSpace(l.Name));
        save.Enabled=ok;
        if(!ok)Notice("请给空白图标填一个名称",true);
        else if(status.ForeColor==Red)Notice("保存后同步到两块屏幕");
    }
    void ReloadPins(int pos){
        busy=true;
        pins.BeginUpdate();
        int top=pins.TopIndex;
        pins.Items.Clear();pins.Items.AddRange(draft.ToArray());
        if(draft.Count>0){
            pins.TopIndex=Math.Min(Math.Max(top,0),draft.Count-1);
            pins.SelectedIndex=Math.Max(0,Math.Min(pos,draft.Count-1));
        }
        pins.EndUpdate();busy=false;
        count.Text=draft.Count+" 项";empty.Visible=draft.Count==0;pins.Visible=draft.Count!=0;
        SetReplace(false);EditSelection();available.Invalidate();CheckNames();
    }
    void EditSelection(){
        busy=true;
        var cur=Current;bool has=cur!=null;
        none.Visible=!has;
        foreach(Control c in new Control[]{icon,nameBox,pickIcon,clearIcon,divider,replace,source})c.Visible=has;
        up.Enabled=has&&Index>0;down.Enabled=has&&Index<draft.Count-1;remove.Enabled=has;
        nameBox.Text=has?cur.Name:"";divider.Checked=has&&cur.Divider;divider.Enabled=has&&Index>0;
        clearIcon.Enabled=has&&!String.IsNullOrEmpty(cur.Picture);
        clearIcon.Visible=clearIcon.Enabled;
        editHeading.Text=has?"编辑图标":"侧栏为空";
        source.Text=has?"显示名称   ·   "+(cur.Missing()?"找不到文件，请替换应用":cur.Source()):"";
        source.ForeColor=has&&cur.Missing()?Red:Quiet;
        icon.Image=has?Tile(cur):null;
        busy=false;Invalidate();
    }
    void MoveTo(int to){MovePin(Index,to);}
    void MovePin(int from,int to){
        if(from<0||to<0||to>=draft.Count||from>=draft.Count||to==from)return;
        var l=draft[from];draft.RemoveAt(from);draft.Insert(to,l);
        ReloadPins(to);Notice("顺序已调整，保存后生效");
    }
    void RemoveCurrent(){
        if(Current==null)return;
        int pos=Index;bool shelf=Current.Id=="sys:desktop";
        draft.RemoveAt(pos);ReloadPins(pos);Notice(shelf?"保存后会还原收起的桌面图标":"已移除，保存后生效");
    }
    void ResetPins(){
        draft.Clear();draft.AddRange(DockCatalog.Defaults());ReloadPins(0);
        query.Clear();FilterApps();Notice("默认排列已载入，保存后生效");
    }
    void SetReplace(bool active){
        replacing=active;
        replace.Text=active?"取消替换":"替换应用";
        caption.Text=active?"选择替换应用":"添加应用";
        fromFile.Text=active?"从文件替换…":"从文件添加…";
        available.Invalidate();
    }
    void ToggleReplace(){
        if(Current==null)return;
        SetReplace(!replacing);
        query.Clear();FilterApps();query.Focus();
        Notice(replacing?"选择一个应用，保留当前位置":"只改侧栏，不卸载软件");
    }
    void Pick(DockLink link){
        int old=IndexOf(link);
        if(old>=0){
            if(replacing)Notice("此应用已在侧栏，请选其他应用");
            else{pins.SelectedIndex=old;Notice("已定位到侧栏里的这个图标");}
            return;
        }
        var l=link.Copy();
        if(replacing&&Current!=null){
            int pos=Index;l.Divider=Current.Divider;draft[pos]=l;ReloadPins(pos);
            Notice("已替换，保存后生效");
        }else{
            draft.Add(l);ReloadPins(draft.Count-1);
            Notice("已添加到末尾，可拖动调整顺序");
        }
    }
    void AddFiles(string[] paths){
        if(paths==null||paths.Length==0)return;
        if(replacing&&paths.Length!=1){Notice("替换时请选择一个文件",true);return;}
        int count=0,skipped=0;
        foreach(var path in paths){
            if(!DockLink.LocalProgram(path)||!File.Exists(path)){skipped++;continue;}
            var link=DockLink.FileLink(path);
            if(IndexOf(link)>=0){Pick(link);continue;}
            Pick(link);count++;
            if(!catalog.Any(c=>c.Id.Equals(link.Id,StringComparison.OrdinalIgnoreCase)))catalog.Add(link);
        }
        if(count>0)FilterApps();
        if(skipped>0)Notice(count>0?"已跳过不支持的文件":"请选择本机 EXE 或 LNK 文件",true);
    }
    void ChooseFile(){
        using(var picker=new OpenFileDialog{Title=replacing?"选择替换应用":"选择应用或快捷方式",Multiselect=!replacing,
              Filter="程序和快捷方式 (*.exe, *.lnk)|*.exe;*.lnk|程序 (*.exe)|*.exe|快捷方式 (*.lnk)|*.lnk",
              DereferenceLinks=false,CheckFileExists=true,RestoreDirectory=true}){
            if(picker.ShowDialog(this)==DialogResult.OK)AddFiles(picker.FileNames);
        }
    }
    void ChoosePicture(){
        if(Current==null)return;
        using(var picker=new OpenFileDialog{Title="选择图标图片",Filter="图标和图片|*.ico;*.png;*.jpg;*.jpeg",RestoreDirectory=true}){
            if(picker.ShowDialog(this)!=DialogResult.OK)return;
            try{ChangePicture(DockCatalog.PictureFromFile(picker.FileName));}
            catch{Notice("无法读取图片，请选择其他图片",true);}
        }
    }
    void ChangePicture(string data){
        if(Current==null)return;
        Current.Picture=data;Bitmap old;icon.Image=null;
        if(icons.TryGetValue(Current,out old)){icons.Remove(Current);old.Dispose();}
        EditSelection();pins.Invalidate();Notice("只改变侧栏里的图标");
    }
    void SaveChanges(){
        if(!save.Enabled)return;
        try{
            var result=DockCatalog.Copy(draft);
            store.Write(result);
            Result=result;FocusIndex=Index;
            DialogResult=DialogResult.OK;Close();
        }catch(Exception){Notice("保存失败，请检查目录写入权限",true);}
    }
    void FilterApps(){
        string key=DockCatalog.SearchKey(query.Text.Trim());
        var items=catalog.Where(l=>key.Length==0||DockCatalog.SearchKey(l.Name).Contains(key)||DockCatalog.MatchKey(l.Name)==DockCatalog.MatchKey(key)).
            OrderBy(l=>IndexOf(l)>=0?1:0).ToArray();
        available.BeginUpdate();available.Items.Clear();available.Items.AddRange(items);
        if(items.Length>0)available.TopIndex=0;
        available.EndUpdate();
        matchCount.Text=loading?"正在读取…":items.Length+" 个结果";
        emptyResult.Visible=items.Length==0;
        emptyResult.Text=loading?"正在读取本机应用…":"没有找到，试试其他名称或从文件选择。";
    }
    void LoadChoices(){
        var thread=new Thread((ThreadStart)(()=>{
            List<DockLink> found=null;
            try{found=DockCatalog.Choices();}catch{}
            try{
                BeginInvoke(new Action(()=>{
                    if(IsDisposed||Disposing)return;
                    loading=false;
                    if(found!=null){
                        var ids=new HashSet<string>(found.Select(c=>c.Id),StringComparer.OrdinalIgnoreCase);
                        found.AddRange(catalog.Where(c=>ids.Add(c.Id)));
                        catalog=found;
                    }else Notice("可用「从文件添加」选择应用",true);
                    FilterApps();
                }));
            }catch(InvalidOperationException){}
        }));
        thread.IsBackground=true;thread.SetApartmentState(ApartmentState.STA);thread.Start();
    }
}
