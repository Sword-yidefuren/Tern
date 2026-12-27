package com.tern.mobile;

import java.util.*;
import java.util.regex.Pattern;
import java.time.LocalDate;
import org.json.*;

final class Campus {
    // Keep these exclusions aligned with src/campus.ts. Never hide items in the archive.
    private static final Pattern shared=Pattern.compile("师生|本科|全体学生|全校学生|全校同学|全校开放|面向全校|本硕|校招|就业|招聘|实习|实训|志愿者|招募|开放预约|校园网|停电|停水");
    private static final Pattern studentContext=Pattern.compile("学生|同学|研究生|硕士生|博士生|毕业|应届|在校生|新生|学分|选课|学籍|教务系统|助学|奖学|大创");
    private static final Pattern staffOnly=Pattern.compile("仅(?:限|面向|供)(?:本校|全校|我校|在职|在岗|在编|专任)*(?:教职工|教师|教工|科研人员)");
    private static final Pattern staffBusiness=Pattern.compile("(?:教职工|教工|教师|教职员工)(?:年度|岗位|专业技术|个人)?(?:职称|绩效|体检|疗休养|工资|薪酬|聘任|聘用|考核|评优|培训|研修|福利|住房公积金)|职称(?:评审|申报|认定)|专业技术职务(?:评审|聘任)");
    private static final Pattern funding=Pattern.compile("自然科学基金|社会科学基金|社科基金|科研基金|科研项目|科技计划项目|科研课题|哲学社会科学规划项目|重点研发计划|重点专项|科技重大专项");
    private static final Pattern grantBusiness=Pattern.compile("申报|立项|获批|获资助|获得|获.{0,15}资助|批准|拨付|到账|经费|结题|验收|限项|指南|评审|公示|预算");
    private static final Pattern graduateOnly=Pattern.compile("(?:研究生|硕士生|博士生)(?:国家|学业|新生)?(?:奖学金|助学金|中期考核|导师遴选|导师资格)|仅限(?:在读)?(?:研究生|硕士生|博士生)");
    private static final Pattern grants=Pattern.compile("科研经费|科研项目经费|(?:教师|教授|团队).{0,20}获.{0,16}(?:经费|基金资助|科研资助)");
    static boolean collapse(String headline,String summary) {
        String title=headline.replaceAll("[\\s\\p{Z}]",""), text=title+"。"+summary.replaceAll("[\\s\\p{Z}]","");
        if(shared.matcher(text).find()) return false;
        if(graduateOnly.matcher(title).find()) return true;
        if(studentContext.matcher(text).find()) return false;
        return staffOnly.matcher(title).find() || staffBusiness.matcher(title).find() ||
            grants.matcher(title).find() || (funding.matcher(title).find() && grantBusiness.matcher(title).find());
    }
    static boolean valid(String url) {
        String prefix="https://nbw.sztu.edu.cn/info/";
        if(url.length()>512 || !url.startsWith(prefix)) return false;
        for(String part:url.substring(prefix.length()).split("/",-1))
            if(part.startsWith(".") || part.endsWith(".") || part.contains("..") ||
                !part.matches("[A-Za-z0-9._-]+")) return false;
        return true;
    }
    final String date;
    final List<JSONObject> all=new ArrayList<>(), visible=new ArrayList<>();
    int added;
    boolean known=true;
    private static void require(boolean ok) throws JSONException {
        if(!ok) throw new JSONException("日报格式或采集记录不符");
    }
    private static String field(JSONObject article,String name,int limit) throws JSONException {
        Object value=article.has(name)?article.get(name):"";
        require(value instanceof String && ((String)value).length()<=limit);
        return ((String)value).trim();
    }
    Campus(String raw) throws JSONException {
        JSONObject doc=new JSONObject(raw.startsWith("\ufeff")?raw.substring(1):raw);
        date=doc.getString("date");
        require(date.matches("[0-9]{4}-[0-9]{2}-[0-9]{2}") && LocalDate.parse(date).getYear()>0);
        JSONArray entries=doc.getJSONArray("articles");
        require(entries.length()>0 && entries.length()<=2000 && doc.isNull("issue"));
        Set<String> seen=new HashSet<>();
        for(int i=0;i<entries.length();i++) {
            JSONObject a=entries.getJSONObject(i);
            String title=field(a,"title",2048),dept=field(a,"department",1024),
                summary=field(a,"summary",32768),url=a.getString("url");
            require(valid(url) && !title.isEmpty() && (a.isNull("is_new") || a.get("is_new") instanceof Boolean));
            if(!seen.add(url)) continue;
            JSONObject row=new JSONObject().put("title",title).put("source",dept.isEmpty()?"公文通":dept)
                .put("summary",summary).put("url",url).put("date",date);
            all.add(row);
            if(a.isNull("is_new")) known=false;
            else if(a.getBoolean("is_new")) {
                added++;
                if(!collapse(title,summary)) visible.add(row);
            }
        }
        if(!doc.isNull("collection")) {
            JSONObject check=doc.getJSONObject("collection");
            require(check.getString("checked_at").matches("(?:[01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]") &&
                known && check.getDouble("matched")==all.size() && check.getDouble("new_count")==added);
        }
        if(!known) visible.clear();
    }
}
