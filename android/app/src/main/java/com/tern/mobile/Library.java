package com.tern.mobile;

import java.util.*;
import org.json.*;

final class Library {
    final List<JSONObject> lessons=new ArrayList<>();
    final LinkedHashMap<String,JSONObject> saved=new LinkedHashMap<>();
    final JSONObject progress;
    Library(String course,String bookmarks,String state) throws JSONException {
        JSONArray stages=new JSONArray(course);
        for(int i=0;i<stages.length();i++) {
            JSONObject stage=stages.getJSONObject(i);
            JSONArray items=stage.getJSONArray("items");
            for(int j=0;j<items.length();j++)
                lessons.add(items.getJSONObject(j).put("stage",stage.getString("name")));
        }
        JSONArray rows=new JSONArray(bookmarks);
        for(int i=0;i<rows.length();i++) {
            JSONObject entry=rows.getJSONObject(i);
            saved.put(entry.getString("key"),entry);
        }
        progress=new JSONObject(state);
    }
    String serialize() {
        JSONArray a=new JSONArray();
        for(JSONObject row:saved.values()) a.put(row);
        return a.toString();
    }
    void toggle(String key,JSONObject item,String source) {
        if(saved.remove(key)!=null) return;
        try {
            saved.put(key,new JSONObject().put("key",key).put("item",item).put("feed",source));
        } catch(JSONException e) {throw new IllegalStateException(e);}
    }
    String mark(JSONObject lesson) {return progress.optString(lesson.optString("id"),"");}
    void set(String key,String value) {
        try {progress.put(key,value);} catch(JSONException e) {throw new IllegalStateException(e);}
    }
    JSONObject recommend(String day,boolean advance) {
        List<JSONObject> pending=new ArrayList<>();
        JSONObject current=null;
        for(JSONObject l:lessons) {
            if(l.optString("id").equals(progress.optString("current"))) current=l;
            if(!"learned".equals(mark(l))) pending.add(l);
        }
        if(!advance && current!=null && day.equals(progress.optString("day"))) return current;
        List<JSONObject> pool=pending.isEmpty()?lessons:pending;
        int start=pool.indexOf(current)+1;
        JSONObject next=pool.get(start%pool.size());
        if(!advance) for(int i=0;i<pool.size();i++) {
            JSONObject candidate=pool.get((start+i)%pool.size());
            if(mark(candidate).equals("retry")) {next=candidate;break;}
        }
        set("current",next.optString("id"));
        set("day",day);
        return next;
    }
}
