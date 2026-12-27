package com.tern.mobile;

import java.util.*;
import org.json.*;

final class Chapters {
    static SortedMap<Integer,String> fetch(Feed.Video v) throws Exception {
        long cid=v.cid;
        if(cid<=0) {
            JSONObject data=new JSONObject(Sync.request("https://api.bilibili.com/x/web-interface/view?bvid="+v.bv))
                .getJSONObject("data");
            if(!v.bv.equals(data.getString("bvid")) || data.getLong("aid")!=v.aid ||
                data.getJSONObject("owner").getLong("mid")!=v.feed.mid) throw new JSONException("投稿不匹配");
            cid=data.getLong("cid");
        }
        if(cid<=0 || v.aid<=0) throw new JSONException("缺少视频编号");
        return parse(Sync.request("https://api.bilibili.com/x/player/v2?aid="+v.aid+"&cid="+cid),v.aid,cid,v.seconds);
    }
    static SortedMap<Integer,String> parse(String body,long aid,long cid,int duration) throws JSONException {
        JSONObject root=new JSONObject(body),data=root.getJSONObject("data");
        if(root.getInt("code")!=0 || data.getLong("aid")!=aid || data.getLong("cid")!=cid)
            throw new JSONException("章节不匹配");
        SortedMap<Integer,String> chapters=new TreeMap<>();
        JSONArray points=data.optJSONArray("view_points");
        if(points!=null) for(int i=0;i<points.length() && chapters.size()<100;i++) {
            JSONObject point=points.getJSONObject(i);
            long start=point.optLong("from",-1);
            String label=point.optString("content","").trim();
            if(start>=0 && start<duration && !label.isEmpty() && label.length()<=300)
                chapters.putIfAbsent((int)start,label);
        }
        return chapters;
    }
}
