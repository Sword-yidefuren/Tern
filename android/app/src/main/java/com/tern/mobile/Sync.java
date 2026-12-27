package com.tern.mobile;

import android.content.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

final class Sync {
    static final ExecutorService WORK = Executors.newSingleThreadExecutor();
    static SharedPreferences prefs(Context context) {
        return context.getSharedPreferences("tern",Context.MODE_PRIVATE);
    }
    static long now() { return System.currentTimeMillis()/1000; }

    static String request(Feed f) throws IOException {
        return request("https://api.bilibili.com/x/web-interface/view?bvid=" + f.seed);
    }
    static String request(String endpoint) throws IOException {
        URL url = new URL(endpoint);
        HttpURLConnection con = (HttpURLConnection) url.openConnection();
        con.setInstanceFollowRedirects(false);
        con.setRequestProperty("User-Agent","Tern/0.2 (Android)");
        con.setConnectTimeout(7000);
        con.setReadTimeout(9000);
        try {
            if (con.getResponseCode() != 200) throw new IOException("HTTP " + con.getResponseCode());
            try (InputStream stream = con.getInputStream(); ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                byte[] data = new byte[16384];
                for (int n; (n=stream.read(data)) != -1;) {
                    if (Thread.currentThread().isInterrupted() || out.size() + n > 8388608) throw new InterruptedIOException();
                    out.write(data,0,n);
                }
                return out.toString(StandardCharsets.UTF_8.name());
            }
        } finally { con.disconnect(); }
    }
    static List<Feed.Video> load(Context c) {
        SharedPreferences p = prefs(c);
        Map<Feed,JSONArray> sources = new LinkedHashMap<>();
        for (Feed feed : Feed.ALL) {
            try { sources.put(feed,new JSONArray(p.getString(feed.seed,"[]"))); }
            catch (JSONException ignored) {}
        }
        try { return Feed.merge(sources); }
        catch (JSONException invalid) { return Collections.emptyList(); }
    }
    private static LinkedHashSet<String> history(SharedPreferences p, String k) {
        LinkedHashSet<String> set = new LinkedHashSet<>();
        if (p.contains(k)) Collections.addAll(set,p.getString(k,"").split(","));
        return set;
    }
    private static String trim(LinkedHashSet<String> set) {
        while (set.size() > 300) set.remove(set.iterator().next());
        return String.join(",",set);
    }
    // All writes and notifications are serialized across user refreshes and scheduled jobs.
    static void check(Context app, boolean manual) {
        SharedPreferences p = prefs(app);
        for (Feed f : Feed.ALL) {
            if (Thread.currentThread().isInterrupted()) return;
            long elapsed = now() - p.getLong("try"+f.seed,0);
            if (elapsed >= 0 && elapsed < (manual ? 15 : 240)) continue;
            long start = now();
            try {
                String body = request(f);
                long at = now();
                JSONArray items = f.parse(body,at);
                List<Feed.Video> videos = Feed.merge(Collections.singletonMap(f,items));
                boolean baseline = p.contains(f.seed);
                LinkedHashSet<String> seen = history(p,"seen"), events = history(p,"events");
                List<Feed.Video> alerts = new ArrayList<>();
                for (Feed.Video v : videos) {
                    if (Feed.announce(v,baseline,at,seen,events)) alerts.add(v);
                }
                if (Thread.currentThread().isInterrupted()) return;
                p.edit().putString(f.seed,items.toString()).putLong("ok"+f.seed,at)
                    .putLong("try"+f.seed,start).remove("err"+f.seed)
                    .putString("seen",trim(seen)).putString("events",trim(events)).apply();
                for (Feed.Video v : alerts) {
                    if (p.getBoolean(v.signal==null?"uploads":"quota",true)) Alerts.send(app,v,false);
                }
            } catch (IOException | JSONException e) {
                if (Thread.currentThread().isInterrupted()) return;
                p.edit().putLong("try"+f.seed,start)
                    .putString("err"+f.seed,e instanceof IOException ? "连接失败" : "合集暂不可用").apply();
            }
        }
    }
}
