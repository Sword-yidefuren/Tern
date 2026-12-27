package com.tern.mobile;

import java.util.*;
import java.time.*;
import org.junit.Test;
import org.json.*;
import static org.junit.Assert.*;

public class FeedTest {
    private static final long T=Instant.parse("2026-12-26T12:00:00Z").getEpochSecond();
    private final Feed f=Feed.ALL[0];

    private Feed.Video video(String id,String title) throws Exception {
        return new Feed.Video(f,new JSONObject().put("bv",id).put("title",title).put("time",T));
    }
    @Test public void chinaDateAndEventKey() {
        LocalDate d=Feed.day(T);
        assertEquals(d.plusDays(1),Feed.day(T+14400));
        assertEquals("Codex:2026-12-27",Feed.classify("Codex 明早重置",d));
        assertEquals("Codex:2026-12-27",Feed.classify("12月27日 Codex 额度刷新",d));
        assertEquals("Gemini:2027-01-01",Feed.classify("Gemini 1月1日额度恢复",d));
        for (String t:new String[]{"Codex 明天重置？","回顾 Codex 重置","Codex 未重置","Codex 重置密码","Codex 更新；产品重置"}) {
            assertNull(Feed.classify(t,d));
        }
    }
    @Test public void firstPollDuplicateAndStale() throws Exception {
        Set<String> seen=new HashSet<>(), events=new HashSet<>();
        Feed.Video first=video(f.seed,"普通快讯");
        assertFalse(Feed.announce(first,false,T,seen,events));
        assertFalse(Feed.announce(first,true,T+1,seen,events));
        assertTrue(Feed.announce(video("BV1000000001","Codex 明早重置"),true,T+2,seen,events));
        assertFalse(Feed.announce(video("BV1000000002","Codex 27日额度刷新"),true,T+3,seen,events));
        assertTrue(Feed.announce(video("BV1000000003","模型快讯"),true,T+10,seen,events));
        assertFalse(Feed.announce(video("BV1000000004","旧消息"),true,T+21601,seen,events));
    }
    @Test public void verifySourceAndMetadata() throws Exception {
        JSONObject episode=new JSONObject().put("bvid",f.seed).put("aid",123456789012345L)
            .put("arc",new JSONObject().put("author",new JSONObject().put("mid",f.mid))
            .put("pubdate",T).put("duration",63).put("title","原视频"));
        JSONObject group=new JSONObject().put("id",f.season).put("mid",f.mid)
            .put("sections",new JSONArray().put(new JSONObject().put("episodes",new JSONArray().put(episode).put(episode))));
        JSONObject response=new JSONObject().put("code",0).put("data",new JSONObject()
            .put("owner",new JSONObject().put("mid",f.mid)).put("ugc_season",group));
        JSONArray parsed=f.parse(response.toString(),T);
        assertEquals(1,parsed.length());
        Feed.Video v=Feed.merge(Collections.singletonMap(f,parsed)).get(0);
        assertEquals(63,v.seconds);
        assertEquals("原视频",v.title);
        assertEquals(123456789012345L,v.aid);
        group.put("mid",7);
        try {f.parse(response.toString(),T);fail();} catch(JSONException expected) {}
        assertFalse(Feed.valid("BV1CgSLzsExH?t=1"));
    }
    @Test public void nativeClientGetsTheExactAidFirst() {
        List<String> attempts = new ArrayList<>();
        assertTrue(VideoLinks.open(f.seed,117847309228642L,(link,pkg)->{
            attempts.add(pkg+" "+link);
            return true;
        }));
        assertEquals(Collections.singletonList("tv.danmaku.bili bilibili://video/117847309228642"),attempts);
    }
    @Test public void nativeUnsupportedUsesBoundHttpsAndThenWeb() {
        String web="https://www.bilibili.com/video/"+f.seed+"/";
        assertTrue(VideoLinks.open(f.seed,9,(link,pkg)->"tv.danmaku.bili".equals(pkg) && web.equals(link)));
        assertTrue(VideoLinks.open(f.seed,9,(link,pkg)->pkg==null && web.equals(link)));
        assertFalse(VideoLinks.open("invalid",9,(link,pkg)->true));
        assertFalse(VideoLinks.open(f.seed,0,(link,pkg)->link.startsWith("bilibili:")));
    }
    @Test public void liveWhenEnabled() throws Exception {
        org.junit.Assume.assumeTrue("1".equals(System.getenv("TERN_TEST_PUBLIC_FEEDS")));
        Map<Feed,JSONArray> sources=new LinkedHashMap<>();
        for (Feed feed:Feed.ALL) {
            JSONArray posts=feed.parse(Sync.request(feed),Sync.now());
            sources.put(feed,posts);
            assertTrue(posts.length()>0);
            assertTrue(posts.getJSONObject(0).getLong("aid")>0);
            assertTrue(posts.getJSONObject(0).getInt("duration")>0);
        }
        List<Feed.Video> videos=Feed.merge(sources);
        System.out.println("Public videos: "+videos.size()+", recent BV: "+videos.get(0).bv);
        assertTrue(videos.size()>0);
    }
}
