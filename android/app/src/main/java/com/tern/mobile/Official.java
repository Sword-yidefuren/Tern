package com.tern.mobile;

import android.content.SharedPreferences;
import java.net.URI;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.util.*;
import java.util.regex.*;
import org.json.*;

final class Official {
    static final String[] NAMES = {"Codex","OpenAI","Antigravity CLI"};
    static final String[] URLS = {
        "https://learn.chatgpt.com/docs/changelog/rss.xml",
        "https://openai.com/news/rss.xml",
        "https://antigravity.google/docs/changelog/?tab=cli"
    };
    private static final Pattern RELEASE = Pattern.compile(
        "id=\"rel-cli-([0-9.]+)\"\\s+data-release-time=\"([0-9]+)\"");
    static boolean valid(String url) {
        try {
            URI u=URI.create(url);
            return url.length()<=2048 && "https".equals(u.getScheme()) &&
                u.getHost()!=null && u.getHost().equals(u.getRawAuthority()) &&
                Arrays.asList("openai.com","www.openai.com","developers.openai.com",
                    "learn.chatgpt.com","help.openai.com","antigravity.google").contains(u.getHost());
        } catch (IllegalArgumentException e) {return false;}
    }
    private static String field(String block,String tag) {
        int a=block.indexOf("<"+tag+">");
        if(a<0) return "";
        a+=tag.length()+2;
        int b=block.indexOf("</"+tag+">",a);
        if(b<a) return "";
        String s=block.substring(a,b).trim();
        if(s.startsWith("<![CDATA[") && s.endsWith("]]>")) s=s.substring(9,s.length()-3);
        return s.replace("&lt;","<").replace("&gt;",">").replace("&quot;","\"")
            .replace("&#39;","'").replace("&apos;","'").replace("&amp;","&")
            .replaceAll("<[^>]{1,500}>"," ").replaceAll("\\s+"," ").trim();
    }
    // Only extract plain text. Never resolve entities, load images or render remote HTML.
    static JSONArray parse(int index,String raw) throws JSONException {
        JSONArray items=new JSONArray();
        Set<String> seen=new HashSet<>();
        Matcher m=RELEASE.matcher(raw);
        int pos=0;
        while(items.length()<16) {
            String title,link,description="";
            long t;
            if(index==2) {
                if(!m.find()) break;
                title=NAMES[index]+" "+m.group(1);
                link=URLS[index]+"#rel-cli-"+m.group(1);
                t=Long.parseLong(m.group(2))/1000;
                int start=raw.indexOf("<h3 class=\"rn-headline\">",m.end());
                int end=raw.indexOf("</h3>",start);
                if(start>=0 && start-m.end()<1400 && end>start && end-start<1600)
                    description=field("<text>"+raw.substring(start,end)+"</text>","text");
            } else {
                int a=raw.indexOf("<item>",pos);
                if(a<0) break;
                int b=raw.indexOf("</item>",a);
                if(b<0) break;
                pos=b+7;
                String block=raw.substring(a,b);
                title=field(block,"title"); link=field(block,"link");
                description=field(block,"description");
                try {
                    t=ZonedDateTime.parse(field(block,"pubDate"),DateTimeFormatter.RFC_1123_DATE_TIME).toEpochSecond();
                } catch(java.time.DateTimeException invalid) {continue;}
            }
            if(title.isEmpty() || title.length()>512 || !valid(link) || t<=0 || t>32503680000L || !seen.add(link)) continue;
            if(description.length()>350) description=description.substring(0,349)+"…";
            items.put(new JSONObject().put("source",NAMES[index]).put("title",title)
                .put("url",link).put("time",t).put("summary",description));
        }
        if(items.length()==0) throw new JSONException("未读到官方更新");
        return items;
    }
    static void refresh(SharedPreferences p,boolean manual) {
        for(int i=0;i<NAMES.length;i++) {
            String key="official:"+i;
            long age=Sync.now()-p.getLong(key+":try",0);
            if(age>=0 && age<(manual?60:3600)) continue;
            SharedPreferences.Editor edit=p.edit().putLong(key+":try",Sync.now());
            try {
                JSONArray result=parse(i,Sync.request(URLS[i]));
                edit.putString(key,result.toString()).putLong(key+":ok",Sync.now()).remove(key+":error");
            } catch(Exception failed) { edit.putBoolean(key+":error",true); }
            edit.apply();
        }
    }
    static List<JSONObject> load(SharedPreferences p) {
        ArrayList<JSONObject> all=new ArrayList<>();
        for(int i=0;i<NAMES.length;i++) {
            try {
                JSONArray arr=new JSONArray(p.getString("official:"+i,"[]"));
                for(int j=0;j<arr.length();j++) all.add(arr.getJSONObject(j));
            } catch(JSONException ignored) {}
        }
        all.sort((a,b)->Long.compare(b.optLong("time"),a.optLong("time")));
        return all;
    }
}
