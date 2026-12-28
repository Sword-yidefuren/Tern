package com.tern.mobile;

import java.net.URI;
import java.time.*;
import java.util.*;
import java.util.regex.*;
import org.jsoup.Jsoup;
import org.jsoup.nodes.*;
import org.json.*;

final class School {
    static final String LIST="https://nbw.sztu.edu.cn/list.jsp?totalpage=734&PAGENUM=1&urltype=tree.TreeTempUrl&wbtreeid=1029";
    static final String HOST="nbw.sztu.edu.cn";
    static final String AUTH="auth.sztu.edu.cn";
    static final String LOGIN="需要学校认证，请打开校方页面";
    static final String DENIED="学校限制访问，已暂停检查";
    static final String CHANGED="列表格式异常，已暂停检查";
    static final String OFFLINE="连接失败，请检查校园网或校外访问状态";
    private static final Pattern DATE=Pattern.compile("\\b(20[0-9]{2}-[0-9]{2}-[0-9]{2})\\b");
    static final class Failure extends Exception {
        Failure(String message) {super(message);}
    }
    static String host(String url) {
        try {
            URI u=URI.create(url);
            String h=u.getHost();
            if(h!=null && h.matches("[a-zA-Z0-9.-]{1,160}")) return h.toLowerCase(Locale.ROOT);
        } catch(RuntimeException ignored) {}
        return "";
    }
    static boolean allowed(String url) {
        String h=host(url);
        if(!HOST.equals(h) && !AUTH.equals(h)) return false;
        URI u=URI.create(url);
        return "https".equals(u.getScheme()) && (h.equalsIgnoreCase(u.getRawAuthority()) ||
            (h+":443").equalsIgnoreCase(u.getRawAuthority()));
    }
    static boolean due(long last,long now,boolean manual) {
        long elapsed=now-last;
        if(elapsed>=0 && elapsed<(manual?30:7200)) return false;
        if(manual) return true;
        ZonedDateTime t=Instant.ofEpochSecond(now).atZone(Feed.ZONE);
        return t.getDayOfWeek().getValue()<=5 && t.getHour()>=8 && t.getHour()<20;
    }
    static void checkStatus(int status) throws Failure {
        if(status==401 || (status>=300 && status<400)) throw new Failure(LOGIN);
        if(status==403 || status==429) throw new Failure(DENIED);
        if(status!=200) throw new Failure(OFFLINE);
    }
    static JSONArray parse(String html) throws Exception {
        Document doc=Jsoup.parse(html);
        if(doc.selectFirst("input[type=password],input[autocomplete=one-time-code]")!=null ||
           doc.title().matches("(?i).*(登录|身份认证|零信任|sign in|log in).*")) throw new Failure(LOGIN);
        if(html.contains("\uFFFD") || !doc.title().contains("公文通")) throw new Failure(CHANGED);
        LinkedHashMap<String,JSONObject> unique=new LinkedHashMap<>();
        for(Element li:doc.select("ul.news-ul > li")) {
            Element link=li.selectFirst(".width04 a[href]");
            if(link==null) throw new Failure(CHANGED);
            String href=link.attr("href").trim();
            if(!href.matches("(?:https://nbw\\.sztu\\.edu\\.cn/|/|\\./)?info/[0-9]+/[0-9]+\\.htm"))
                throw new Failure(CHANGED);
            String url=URI.create(LIST).resolve(href).toString();
            String title=link.attr("title").trim();
            if(title.isEmpty()) title=link.text().trim();
            Element department=li.selectFirst(".width03");
            String source=department==null?"":department.text().trim();
            Element date=li.selectFirst(".width01");
            Matcher m=DATE.matcher(date==null?"":date.text());
            if(!m.find()) {
                Element other=li.selectFirst(".width06");
                m=DATE.matcher(other==null?"":other.text());
                if(!m.find()) throw new Failure(CHANGED);
            }
            String day=LocalDate.parse(m.group(1)).toString();
            if(!Campus.valid(url) || title.isEmpty() || title.length()>1024 || source.length()>256)
                throw new Failure(CHANGED);
            if(!unique.containsKey(url)) unique.put(url,new JSONObject().put("url",url).put("date",day)
                .put("title",title).put("source",source.isEmpty()?"公文通":source));
        }
        if(unique.isEmpty() || unique.size()>100) throw new Failure(CHANGED);
        return new JSONArray(unique.values());
    }
    // A successful first read establishes the baseline. Dates in the list drive today's view.
    static JSONObject merge(JSONObject previous,JSONArray rows,long now) throws JSONException {
        JSONArray history=previous.optJSONArray("history");
        Set<String> seen=new LinkedHashSet<>();
        if(history!=null) for(int i=0;i<history.length();i++) seen.add(history.getString(i));
        String today=Feed.day(now).toString();
        LinkedHashMap<String,JSONObject> merged=new LinkedHashMap<>();
        int notify=0;
        for(int i=0;i<rows.length();i++) {
            JSONObject row=rows.getJSONObject(i);
            String url=row.getString("url");
            boolean fresh=!seen.remove(url);
            seen.add(url);
            if(history!=null && fresh && !Campus.collapse(row.getString("title"),"")) notify++;
            merged.put(url,row);
        }
        JSONArray old=previous.optJSONArray("rows");
        if(old!=null) for(int i=0;i<old.length();i++) {
            JSONObject row=old.getJSONObject(i);
            if(merged.size()<500 && today.equals(row.getString("date"))) merged.putIfAbsent(row.getString("url"),row);
        }
        while(seen.size()>1000) seen.remove(seen.iterator().next());
        return new JSONObject().put("rows",new JSONArray(merged.values())).put("at",now)
            .put("history",new JSONArray(seen)).put("notify",notify);
    }
}
