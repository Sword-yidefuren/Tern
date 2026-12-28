package com.tern.mobile;

import java.time.*;
import org.json.*;
import org.junit.*;
import static org.junit.Assert.*;

public class SchoolTest {
    private static final String TOP="<title>公文通</title><a href='info/1/999.htm'>导航</a><ul class=news-ul>";
    private static final long MONDAY=ZonedDateTime.of(2026,12,28,9,5,0,0,Feed.ZONE).toEpochSecond();
    private static String row(int n,String title) {
        return "<li><div class=width01>2026-12-28</div><div class=width03>教务部</div>"+
            "<div class=width04><a href='info/1/"+n+".htm' title='"+title+"'>短标题</a></div></li>";
    }
    @Test public void onlyNoticeRows() throws Exception {
        JSONArray a=School.parse(TOP+row(1,"实习")+row(1,"实习")+row(2,"教师培训"));
        assertEquals(2,a.length());
        assertEquals("实习",a.getJSONObject(0).getString("title"));
        assertEquals("https://nbw.sztu.edu.cn/info/1/1.htm",a.getJSONObject(0).getString("url"));
    }
    @Test public void rejectsUnexpectedPages() throws Exception {
        for(String s:new String[]{TOP,TOP+"<li>broken",TOP+row(1,"实习").replace("info/","//evil.invalid/info/"),
                TOP+row(2,"test")+"<input type=password>","<title>统一身份认证</title>"}) {
            try {School.parse(s);fail();}catch(School.Failure expected) {}
        }
        for(int status:new int[]{301,302,307,401,403,429,500}) {
            try {School.checkStatus(status);fail();} catch(School.Failure expected) {
                assertEquals(status==500,School.OFFLINE.equals(expected.getMessage()));
            }
        }
    }
    @Test public void httpsAllowlist() {
        assertTrue(School.allowed(School.LIST));
        assertTrue(School.allowed("https://auth.sztu.edu.cn/"));
        for(String u:new String[]{"http://nbw.sztu.edu.cn/","https://nbw.sztu.edu.cn.bad.example/",
                "https://host@nbw.sztu.edu.cn","file:///a","javascript:void(0)","https://nbw.sztu.edu.cn:444/"})
            assertFalse(School.allowed(u));
    }
    @Test public void baselineAndRepeat() throws Exception {
        JSONObject first=School.merge(new JSONObject(),School.parse(TOP+row(1,"实习")),MONDAY);
        assertEquals(0,first.getInt("notify"));
        JSONArray update=School.parse(TOP+row(2,"教师培训")+row(3,"招聘")+row(4,"科研经费与本科生实习"));
        JSONObject second=School.merge(first,update,MONDAY+7200);
        assertEquals(2,second.getInt("notify"));
        assertEquals(4,second.getJSONArray("rows").length());
        JSONObject again=School.merge(second,update,MONDAY+86400);
        assertEquals(0,again.getInt("notify"));
        assertEquals(3,again.getJSONArray("rows").length());
    }
    @Test public void workingHours() {
        assertTrue(School.due(0,MONDAY,false));
        assertFalse(School.due(0,MONDAY-86400,false));
        assertFalse(School.due(0,MONDAY-7200,false));
        assertFalse(School.due(MONDAY-7100,MONDAY,false));
        assertFalse(School.due(MONDAY-10,MONDAY,true));
        assertTrue(School.due(0,MONDAY-86400,true));
    }
    @Test public void liveStructureOnly() throws Exception {
        Assume.assumeTrue("1".equals(System.getenv("TERN_TEST_CAMPUS")));
        JSONArray rows=School.parse(Sync.request(School.LIST));
        System.out.println("Rows recognized: "+rows.length());
        assertTrue(rows.length()>0);
    }
}
