package com.tern.mobile;

import org.json.*;
import org.junit.*;
import static org.junit.Assert.*;

public class UpdateTest {
    @Test public void liveSources() throws Exception {
        Assume.assumeTrue("1".equals(System.getenv("TERN_TEST_PUBLIC_FEEDS")));
        String errors="";
        for(int i=0;i<3;i++) try {
            JSONArray items=Official.parse(i,Sync.request(Official.URLS[i]));
            System.out.println(Official.NAMES[i]+" "+items.length()+" "+items.getJSONObject(0).getString("title"));
        } catch(Exception e) {errors+=Official.NAMES[i]+" "+e+"\n";}
        assertEquals("",errors);
    }
    @Test public void liveChapters() throws Exception {
        Assume.assumeTrue("1".equals(System.getenv("TERN_TEST_PUBLIC_FEEDS")));
        Feed.Video v=new Feed.Video(Feed.ALL[2],new JSONObject().put("bv",Feed.ALL[2].seed)
            .put("aid",117847309228642L).put("cid",44772560451L).put("duration",862).put("time",1).put("title","test"));
        int n=Chapters.fetch(v).size();
        System.out.println("chapters "+n);
        assertTrue(n>0);
    }
    @Test public void campusFilters() {
        assertTrue(Campus.collapse("教职工年度考核",""));
        assertTrue(Campus.collapse("研究生国家奖学金",""));
        assertTrue(Campus.collapse("自然科学基金项目申报",""));
        assertFalse(Campus.collapse("科研经费申报","招募本科生实习"));
        assertFalse(Campus.collapse("就业招聘",""));
        assertFalse(Campus.collapse("讲座",""));
    }
    private static final String URL="https://nbw.sztu.edu.cn/info/1/2.htm";
    private static final String DOC="{\"date\":\"2026-01-01\",\"articles\":[{\"title\":\"实习\",\"url\":\""+URL+"\",\"is_new\":true}]}";
    @Test public void campusReport() throws Exception {
        assertEquals(1,new Campus(DOC).visible.size());
        assertFalse(new Campus(DOC.replace("true","null")).known);
        assertEquals(0,new Campus(DOC.replace("实习","科研经费")).visible.size());
        assertEquals(1,new Campus(DOC.replace("实习","科研经费")).all.size());
        assertFalse(Campus.valid(URL+"/../x"));
        assertFalse(Campus.valid(URL+"?go=elsewhere"));
        assertFalse(Campus.valid(URL.replace("/1/","/%2f/")));
    }
    @Test(expected=JSONException.class) public void invalidCounts() throws Exception {
        new Campus(DOC.replace("\"articles\"","\"collection\":{\"checked_at\":\"10:00:00\",\"matched\":1,\"new_count\":0},\"articles\""));
    }
    @Test public void links() throws Exception {
        assertFalse(Official.valid("https://openai.com.example.org/"));
        assertFalse(Official.valid("http://openai.com/"));
        assertFalse(Official.valid("https://example.org@openai.com/"));
        assertTrue(Official.valid("https://openai.com/news/"));
        assertTrue(VideoLinks.open(Feed.ALL[0].seed,5,42,(s,p)->p==null && s.endsWith("?t=42")));
        assertTrue(VideoLinks.open(Feed.ALL[0].seed,5,42,(s,p)->s.contains("start_progress=42000")));
    }
    @Test public void parseChapters() throws Exception {
        String body="{\"code\":0,\"data\":{\"aid\":1,\"cid\":2,\"view_points\":[{\"from\":15,\"content\":\"skip\"},{\"from\":2,\"content\":\"ok\"}]}}";
        assertEquals(1,Chapters.parse(body,1,2,15).size());
        try {Chapters.parse(body,1,3,15);fail();} catch(JSONException expected) {}
    }
    @Test public void libraryRestores() throws Exception {
        String course=new String(java.nio.file.Files.readAllBytes(
            java.nio.file.Paths.get("src/main/assets/stages.json")),java.nio.charset.StandardCharsets.UTF_8);
        Library lib=new Library(course,"[]","{}");
        assertEquals(16,lib.lessons.size());
        JSONObject first=lib.recommend("2026-01-01",false);
        String id=first.getString("id");
        lib.toggle("tip:"+id,first,"");
        lib.set(id,"retry");
        JSONObject second=lib.recommend("2026-01-01",true);
        assertNotEquals(first,second);
        lib=new Library(course,lib.serialize(),lib.progress.toString());
        assertEquals(second.getString("id"),lib.recommend("2026-01-01",false).getString("id"));
        assertEquals(id,lib.recommend("2026-01-02",false).getString("id"));
        assertEquals(1,lib.saved.size());
        lib.toggle("tip:"+id,first,"");
        assertEquals("[]",lib.serialize());
    }
    @Test public void noSilentLoss() throws Exception {
        JSONArray rows=new JSONArray();
        for(int i=0;i<12;i++) rows.put(new JSONObject().put("title","实习 "+i).put("url",URL+i).put("is_new",true));
        rows.put(rows.getJSONObject(0));
        Campus report=new Campus(new JSONObject().put("date","2026-02-28").put("articles",rows).toString());
        assertEquals(12,report.visible.size());
        assertEquals(12,report.added);
    }
    @Test public void safeFeedParsing() throws Exception {
        String item="<item><title><![CDATA[Tips &amp; news]]></title><link>https://openai.com/news/</link>"+
            "<pubDate>Wed, 23 Dec 2026 00:00:00 GMT</pubDate></item>";
        JSONArray a=Official.parse(1,item+item+item.replace("openai.com","invalid.example"));
        assertEquals(1,a.length());
        assertEquals("Tips & news",a.getJSONObject(0).getString("title"));
    }
}
