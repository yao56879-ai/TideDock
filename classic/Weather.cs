using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Threading.Tasks;
using System.Web.Script.Serialization;

public sealed class CoastCity {
    public string Name {get;set;}
    public string Region {get;set;}
    public double Lat {get;set;}
    public double Lon {get;set;}
    public CoastCity(){}
    public CoastCity(string name,string region,double lat,double lon){
        Name=name;Region=region;Lat=Math.Round(lat,2);Lon=Math.Round(lon,2);
    }
    public bool Valid(){return !String.IsNullOrWhiteSpace(Name)&&Lat>=-90&&Lat<=90&&Lon>=-180&&Lon<=180;}
    public string Key(){return Lat.ToString("F2",CultureInfo.InvariantCulture)+","+Lon.ToString("F2",CultureInfo.InvariantCulture);}
    public override string ToString(){return String.IsNullOrWhiteSpace(Region)?Name:Name+"   ·   "+Region;}
}
public sealed class SkyReport {
    public long time {get;set;}
    public int? weather_code {get;set;}
    public bool Valid(long now){
        return weather_code.HasValue&&WeatherService.Known(weather_code.Value)&&time<=now+900&&time>now-7200;
    }
}
public static class WeatherService {
    public static readonly CoastCity[] Common={
        new CoastCity("杭州","浙江",30.29,120.16),new CoastCity("宁波","浙江",29.88,121.55),
        new CoastCity("上海","上海",31.23,121.47),new CoastCity("北京","北京",39.91,116.40),
        new CoastCity("深圳","广东",22.55,114.07),new CoastCity("广州","广东",23.12,113.25)
    };
    static readonly DateTime Epoch=new DateTime(1970,1,1,0,0,0,DateTimeKind.Utc);
    public static long Now(){return (long)(DateTime.UtcNow-Epoch).TotalSeconds;}
    public static string LocalTime(long seconds){return Epoch.AddSeconds(seconds).ToLocalTime().ToString("HH:mm");}
    static readonly HttpClient Client;
    static WeatherService(){
        ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12;
        Client=new HttpClient(new HttpClientHandler{AllowAutoRedirect=false}){Timeout=TimeSpan.FromSeconds(13)};
        Client.DefaultRequestHeaders.UserAgent.ParseAdd("TideDock/3.3");
    }
    public static bool Known(int c){
        switch(c){
            case 0:case 1:case 2:case 3:case 45:case 48:
            case 51:case 53:case 55:case 56:case 57:
            case 61:case 63:case 65:case 66:case 67:
            case 71:case 73:case 75:case 77:case 80:case 81:case 82:case 85:case 86:
            case 95:case 96:case 97:case 99:return true;
            default:return false;
        }
    }
    public static string Sky(int code){
        if(!Known(code)||code<=2)return "";
        if(code<=48)return "Mist";
        if((code>=71&&code<=77)||code==85||code==86)return "Snow";
        return "Rain";
    }
    public static string Describe(int code){
        if(code==0)return "晴";
        if(code==1||code==2)return "少云";
        if(code==3)return "阴";
        if(code==45||code==48)return "雾";
        if(Sky(code)=="Snow")return "降雪";
        if(code>=95)return "雷雨";
        return "降雨";
    }
    public class Envelope {public SkyReport current {get;set;}}
    public class Result {public CityHit[] results{get;set;}}
    public class CityHit {
        public string name{get;set;}public string admin1{get;set;}public string admin2{get;set;}
        public string feature_code{get;set;}public string country_code{get;set;}
        public double latitude{get;set;}public double longitude{get;set;}public long population{get;set;}
    }
    public static async Task<SkyReport> Current(CoastCity city){
        if(!city.Valid())throw new InvalidDataException();
        string url=String.Format(CultureInfo.InvariantCulture,
            "https://api.open-meteo.com/v1/forecast?latitude={0:F2}&longitude={1:F2}&current=weather_code&timeformat=unixtime",city.Lat,city.Lon);
        string raw=await Client.GetStringAsync(url).ConfigureAwait(false);
        var reply=new JavaScriptSerializer().Deserialize<Envelope>(raw);
        if(reply==null||reply.current==null||!reply.current.Valid(Now()))throw new InvalidDataException();
        return reply.current;
    }
    public static string Clean(string name){
        name=name.Trim();
        if(name.Length>2 && "市区县".Contains(name[name.Length-1]))name=name.Substring(0,name.Length-1);
        return name;
    }
    public static async Task<List<CoastCity>> Find(string query){
        string name=Clean(query);
        var found=Common.Where(c=>c.Name.Equals(name,StringComparison.OrdinalIgnoreCase)).ToList();
        if(found.Count>0)return found;
        if(name.Length==0)return found;
        string url="https://geocoding-api.open-meteo.com/v1/search?name="+Uri.EscapeDataString(name)+"&count=20&language=zh&format=json";
        var raw=await Client.GetStringAsync(url).ConfigureAwait(false);
        var list=new JavaScriptSerializer().Deserialize<Result>(raw);
        if(list==null||list.results==null)return found;
        foreach(var hit in list.results.Where(c=>c.name!=null).OrderByDescending(c=>c.country_code=="CN").ThenByDescending(c=>c.name==name)
                  .ThenByDescending(c=>c.population).ThenByDescending(c=>c.feature_code=="PPLA")){
            string region=String.Join(" · ",new[]{hit.country_code=="CN"?"":hit.country_code,hit.admin1,hit.admin2}
                .Where(s=>!String.IsNullOrWhiteSpace(s)&&s!=hit.name).Distinct().ToArray());
            var city=new CoastCity(hit.name,region,hit.latitude,hit.longitude);
            if(city.Valid()&&!found.Any(c=>c.Key()==city.Key()))found.Add(city);
        }
        return found;
    }
}
