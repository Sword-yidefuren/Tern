package com.tern.mobile;

import java.time.*;
import java.util.*;
import java.util.regex.*;
import org.json.*;

final class Feed {
    static final ZoneId ZONE = ZoneId.of("Asia/Shanghai");
    static final Feed[] ALL = {
        new Feed("BV1CgSLzsExH", 1802759954L, 8820518, "渐近自由JJZY", "突发快讯"),
        new Feed("BV1fiS5zmETf", 3706929260006322L, 7569444, "黑鸦Heya", "AI 日报"),
        new Feed("BV1MSSMz1ETi", 1802759954L, 8305190, "渐近自由JJZY", "AI 日报")
    };
    final String seed, author, series;
    final long mid, season;
    Feed(String seed, long mid, long season, String author, String series) {
        this.seed = seed; this.mid = mid; this.season = season;
        this.author = author; this.series = series;
    }
    static boolean valid(String id) { return id != null && id.matches("BV[a-zA-Z0-9]{10}"); }
    static LocalDate day(long seconds) {
        return Instant.ofEpochSecond(seconds).atZone(ZONE).toLocalDate();
    }
    static final class Video {
        final String bv, title, signal;
        final long published, aid, cid;
        final JSONObject raw;
        final int seconds;
        final Feed feed;
        Video(Feed feed, JSONObject v) throws JSONException {
            this.feed = feed;
            raw = v; cid = v.optLong("cid");
            bv = v.getString("bv"); title = v.getString("title");
            seconds = v.optInt("duration"); published = v.getLong("time");
            aid = v.optLong("aid");
            signal = classify(title, day(published));
        }
    }
    JSONArray parse(String raw, long now) throws JSONException {
        JSONObject response = new JSONObject(raw);
        if (response.getInt("code") != 0) throw new JSONException("接口暂不可用");
        JSONObject d = response.getJSONObject("data"), group = d.getJSONObject("ugc_season");
        if (d.getJSONObject("owner").getLong("mid") != mid || group.getLong("mid") != mid
                || group.getLong("id") != season) throw new JSONException("合集不匹配");
        JSONArray sections = group.getJSONArray("sections");
        ArrayList<JSONObject> items = new ArrayList<>();
        for (int i = 0; i < sections.length(); i++) {
            JSONArray episodes = sections.getJSONObject(i).getJSONArray("episodes");
            for (int j = 0; j < episodes.length(); j++) {
                JSONObject e = episodes.optJSONObject(j);
                if (e == null) continue;
                JSONObject a = e.optJSONObject("arc");
                if (a == null || a.optJSONObject("author") == null ||
                        a.getJSONObject("author").optLong("mid") != mid) continue;
                String bv = e.optString("bvid"), title = a.optString("title","").trim().replaceAll("\\s+", " ");
                long published = a.optLong("pubdate");
                if (!valid(bv) || title.isEmpty() || title.length() > 512 || published <= 0 || published > now) continue;
                items.add(new JSONObject().put("bv",bv).put("title",title).put("time",published)
                        .put("duration",a.optInt("duration")).put("aid",e.optLong("aid")).put("cid",e.optLong("cid")));
            }
        }
        items.sort((a,b) -> Long.compare(b.optLong("time"),a.optLong("time")));
        HashSet<String> unique = new HashSet<>();
        JSONArray result = new JSONArray();
        for (JSONObject v : items) {
            if (unique.add(v.optString("bv"))) result.put(v);
            if (result.length() == 20) break;
        }
        if (result.length() == 0) throw new JSONException("暂无有效投稿");
        return result;
    }

    private static final Pattern UNCERTAIN = Pattern.compile(
        "[?？]|可能|或将|有望|疑似|传闻|猜测|预测|暗示|求重置|会不会|快回来|快来重置|未重置|并未|没有|取消|辟谣|不重置|还没|没重置|不会|何时|什么时候|能否|再次呼吁|上周|回顾|昨天|昨日|前天|据传|网传|爆料|教程|怎么|如何|按钮|重置机制|重置规则|开胃菜|呼吁|密码|上下文|密钥|重置设置|重置时间表|重置失败|尚未|并非");
    private static final Pattern RESET = Pattern.compile(
        "重置|额度(?:已|即将|全部|再次)?(?:刷新|补满|恢复|翻倍|补偿|到账)|(?:刷新|恢复|补满|补偿).{0,4}额度");
    private static final Pattern DATE = Pattern.compile("(?:(\\d{1,2})月)?(\\d{1,2})\\s*[日号]");
    static String classify(String title, LocalDate day) {
        for (String clause : title.split("[；;|。｜]")) {
            if (UNCERTAIN.matcher(clause).find() || !RESET.matcher(clause).find()) continue;
            String t = clause.toLowerCase(Locale.ROOT);
            String product = t.contains("codex") ? "Codex" :
                t.contains("antigravity") || t.contains("反重力") ? "Antigravity" :
                t.contains("gemini") ? "Gemini" : t.contains("chatgpt") ? "ChatGPT" :
                t.contains("deepseek") ? "DeepSeek" : null;
            if (product == null) continue;
            Matcher m = DATE.matcher(t);
            LocalDate target = day;
            if (m.find()) {
                int d = Integer.parseInt(m.group(2));
                int month = m.group(1) == null ? 0 : Integer.parseInt(m.group(1));
                while (target.isBefore(day.plusDays(8)) && (target.getDayOfMonth() != d ||
                        (month != 0 && target.getMonthValue() != month))) target = target.plusDays(1);
                if (target.isAfter(day.plusDays(7))) continue;
            } else if (t.matches(".*(明天|明早|明日|今明|明晨).*")) target = day.plusDays(1);
            return product + ":" + target;
        }
        return null;
    }

    static List<Video> merge(Map<Feed,JSONArray> sources) throws JSONException {
        ArrayList<Video> result = new ArrayList<>();
        HashSet<String> seen = new HashSet<>();
        for (Map.Entry<Feed,JSONArray> entry : sources.entrySet()) {
            JSONArray arr = entry.getValue();
            for (int i = 0; i < arr.length(); i++) {
                Video v = new Video(entry.getKey(), arr.getJSONObject(i));
                if (valid(v.bv) && seen.add(v.bv)) result.add(v);
            }
        }
        result.sort((a,b) -> Long.compare(b.published, a.published));
        return result;
    }
    // Keep separate identities for visible posts and time-sensitive alerts.
    static boolean announce(Video v, boolean baseline, long now, Set<String> seen, Set<String> events) {
        boolean fresh = seen.add(v.bv) && baseline && now >= v.published && now-v.published <= 21600;
        if (v.signal == null) return fresh;
        return events.add(v.signal) && fresh && !LocalDate.parse(v.signal.split(":")[1]).isBefore(day(now));
    }
}
