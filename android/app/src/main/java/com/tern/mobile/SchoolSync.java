package com.tern.mobile;

import android.app.*;
import android.content.*;
import android.webkit.CookieManager;
import android.webkit.WebSettings;
import java.net.*;
import java.io.*;
import java.util.concurrent.*;
import org.json.*;

final class SchoolSync {
    static final ExecutorService WORK=Executors.newSingleThreadExecutor();
    static final String CHANNEL="school";
    static final String OPEN="com.tern.app.OPEN_SCHOOL";
    static SharedPreferences data(Context c) {
        return c.getSharedPreferences("school",Context.MODE_PRIVATE);
    }
    static JSONObject previous(SharedPreferences p) throws JSONException {
        return new JSONObject(p.getString("snapshot","{}"));
    }
    static boolean automatic(SharedPreferences p) {
        return p.getBoolean("automatic",false) && !p.getBoolean("paused",false);
    }
    private static String request(Context app) throws Exception {
        // Use the WebView's own session only at this fixed HTTPS endpoint.
        // Never forward it through redirects, other feeds, app preferences or logs.
        HttpURLConnection http=(HttpURLConnection)new URL(School.LIST).openConnection();
        http.setInstanceFollowRedirects(false);
        http.setUseCaches(false);
        http.setConnectTimeout(8000);
        http.setReadTimeout(10000);
        try {
            String cookies=CookieManager.getInstance().getCookie(School.LIST);
            http.setRequestProperty("User-Agent",WebSettings.getDefaultUserAgent(app));
            if(cookies!=null && !cookies.isEmpty()) http.setRequestProperty("Cookie",cookies);
            School.checkStatus(http.getResponseCode());
            return Reports.read(http.getInputStream());
        } finally {http.disconnect();}
    }
    // A disconnect invalidates in-flight work, even when a network read cannot be cancelled.
    static String check(Context app,boolean manual,long generation) {
        SharedPreferences p=data(app);
        synchronized(SchoolSync.class) {
            if(p.getLong("generation",0)!=generation || !manual && !automatic(p)) return "";
            if(!School.due(p.getLong("tried",0),Sync.now(),manual)) return manual?"请间隔 30 秒再刷新":"";
            p.edit().putLong("tried",Sync.now()).apply();
        }
        String error;
        try {
            String html=request(app);
            JSONArray rows=School.parse(html);
            long at=Sync.now();
            synchronized(SchoolSync.class) {
                if(Thread.currentThread().isInterrupted() || generation!=p.getLong("generation",0) ||
                    !manual && !automatic(p)) return "";
                JSONObject next=School.merge(previous(p),rows,at);
                p.edit().putString("snapshot",next.toString()).remove("error").remove("paused").apply();
                int fresh=next.getInt("notify");
                if(!manual && fresh>0) alert(app,"新发现 "+fresh+" 条通知，点此查看");
                return "已检查 "+rows.length()+" 条公文";
            }
        } catch(School.Failure e) {error=e.getMessage();}
          catch(IOException e) {error=School.OFFLINE;}
          catch(Exception e) {error=School.CHANGED;}
        synchronized(SchoolSync.class) {
            if(Thread.currentThread().isInterrupted() || generation!=p.getLong("generation",0) ||
                    !manual && !automatic(p)) return "";
            boolean pause=!School.OFFLINE.equals(error);
            SharedPreferences.Editor edit=p.edit().putString("error",error);
            if(pause) edit.putBoolean("paused",true);
            edit.apply();
            if(!manual && pause) alert(app,"自动检查已暂停，请打开公文通查看");
            return error;
        }
    }
    static synchronized void clear(Context c) {
        SharedPreferences p=data(c);
        p.edit().clear().putLong("generation",p.getLong("generation",0)+1).apply();
        SchoolJob.schedule(c);
        c.getSystemService(NotificationManager.class).cancel(2103);
    }
    static void channel(Context c) {
        c.getSystemService(NotificationManager.class).createNotificationChannel(
            new NotificationChannel(CHANNEL,"校园公文通",NotificationManager.IMPORTANCE_DEFAULT));
    }
    private static void alert(Context c,String message) {
        if(!Alerts.available(c,CHANNEL)) return;
        Intent intent=new Intent(c,MainActivity.class).setAction(OPEN)
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP|Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent tap=PendingIntent.getActivity(c,2103,intent,PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT);
        Notification n=new Notification.Builder(c,CHANNEL).setSmallIcon(R.drawable.notice)
            .setContentTitle("Tern · 公文通").setContentText(message)
            .setVisibility(Notification.VISIBILITY_PRIVATE).setAutoCancel(true).setContentIntent(tap).build();
        try {c.getSystemService(NotificationManager.class).notify(2103,n);}
        catch(SecurityException ignored) {}
    }
}
