package com.tern.mobile;

import android.app.*;
import android.content.*;
import android.graphics.*;
import android.graphics.drawable.*;
import android.net.Uri;
import android.os.*;
import android.provider.Settings;
import android.view.*;
import android.widget.*;
import java.time.*;
import java.time.format.DateTimeFormatter;
import java.util.List;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

public final class MainActivity extends Activity {
    private static final int INK=0xff212623, MUTED=0xff626964, PAPER=0xfff7f6f2,
        RUST=0xffab4225, PEACH=0xfffbe8dc, GREEN=0xff286254, MINT=0xffe5f2ea, WHITE=0xffffffff;
    private static final int FULL=-1, WRAP=-2;
    private SharedPreferences prefs;
    private LinearLayout list, tabs;
    private ScrollView scroller;
    private TextView status;
    private ImageButton refresh;
    private int tab;
    private boolean busy, scheduled;
    private final Handler clock = new Handler(Looper.getMainLooper());
    private final Runnable check = new Runnable(){
        @Override public void run() { sync(false); clock.postDelayed(this,300000); }
    };

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        prefs=Sync.prefs(this);
        school=SchoolSync.data(this);
        SchoolSync.channel(this);
        Alerts.channels(this);
        if (state != null) tab=state.getInt("tab");
        init(state);
        if(state==null && SchoolSync.OPEN.equals(getIntent().getAction())) {screen=2;tab=1;}
        LinearLayout page=column();
        page.setBackgroundColor(PAPER);
        if (Build.VERSION.SDK_INT>=30) {
            getWindow().setDecorFitsSystemWindows(false);
            page.setOnApplyWindowInsetsListener((v,insets)->{
                Insets edges=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());
                v.setPadding(edges.left,edges.top,edges.right,edges.bottom);
                return insets;
            });
        }
        LinearLayout top=row(); pad(top,20,14,12,12);
        ImageView icon=new ImageView(this);
        icon.setImageResource(R.drawable.tern);
        top.addView(icon,dp(34),dp(34));
        TextView name=text("Tern",25,INK,true); pad(name,10,0,0,0);
        grow(top,name);
        refresh=action(R.drawable.refresh,"刷新",v->sync(true));
        top.addView(refresh);
        top.addView(action(R.drawable.bell,"订阅与提醒",v->settings()));
        page.addView(top);
        LinearLayout title=row();pad(title,20,6,20,4);
        heading=text("",26,INK,true);
        grow(title,heading);
        status=text("",12,MUTED,false);
        title.addView(status);
        page.addView(title);
        tabs=row(); pad(tabs,20,10,20,12);
        page.addView(tabs);
        scroller=new ScrollView(this);
        scroller.setVerticalScrollBarEnabled(false);
        list=column(); pad(list,18,0,18,24);
        scroller.addView(list,new ScrollView.LayoutParams(FULL,WRAP));
        page.addView(scroller,new LinearLayout.LayoutParams(FULL,0,1));
        navigation=row();navigation.setBackgroundColor(WHITE);pad(navigation,10,6,10,6);
        page.addView(navigation);
        setContentView(page);
        loadReports(Collections.emptyList(),wanted,null);
        if (Build.VERSION.SDK_INT>=33 && !prefs.contains("requested") &&
                !getSystemService(NotificationManager.class).areNotificationsEnabled()) {
            requestNotifications();
        }
    }
    @Override protected void onSaveInstanceState(Bundle state) {
        state.putInt("screen",screen);state.putString("date",wanted);
        state.putInt("tab",tab); super.onSaveInstanceState(state);
    }
    @Override protected void onResume() {
        super.onResume();
        school.registerOnSharedPreferenceChangeListener(schoolChange);
        SchoolJob.schedule(this);
        scheduled=PollService.schedule(this);
        render(); clock.post(check);
    }
    @Override protected void onPause() {
        school.unregisterOnSharedPreferenceChangeListener(schoolChange);
        clock.removeCallbacks(check); super.onPause();
    }
    private void sync(boolean manual) {
        if(manual && screen==2 && tab!=2) {checkCampus();return;}
        if(!webBusy) {
            webBusy=true;
            OFFICIAL.execute(()->{
                try {Official.refresh(prefs,manual);}
                finally {runOnUiThread(()->{webBusy=false;render();});}
            });
        }
        if (busy) return;
        busy=true;
        if(screen==1) status.setText("正在更新…");
        refresh.setEnabled(false);
        refresh.animate().rotationBy(360).setDuration(650).start();
        Context app=getApplicationContext();
        Sync.WORK.execute(()->{
            try { Sync.check(app,manual); }
            finally {
                runOnUiThread(()->{
                    busy=false;
                    if (!isDestroyed() && !isFinishing()) {
                        refresh.setEnabled(true);
                        render();
                        if (manual && screen<=1) scroller.scrollTo(0,0);
                    }
                });
            }
        });
    }
    private static String time(long t) {
        return Instant.ofEpochSecond(t).atZone(Feed.ZONE).format(DateTimeFormatter.ofPattern("HH:mm",Locale.CHINA));
    }
    private String duration(int s) {
        if (s<=0) return "";
        return "  ·  "+(s>=3600 ? s/3600+":" : "")+String.format(Locale.ROOT,"%02d:%02d",(s/60)%60,s%60);
    }
    private static final String[] PAGES={"今日","AI 情报","公文通","我的"};
    private static final ExecutorService OFFICIAL=Executors.newSingleThreadExecutor();
    private static final ExecutorService PLAYER=Executors.newSingleThreadExecutor();
    private int screen,limit=30;
    private LinearLayout navigation;
    private TextView heading;
    private Library library;
    private SharedPreferences local;
    private Reports reports;
    private List<String> dates=new ArrayList<>();
    private Campus latest,selected;
    private boolean importing,webBusy;
    private String wanted,reportError;

    private void init(Bundle state) {
        if(state!=null) {screen=state.getInt("screen");wanted=state.getString("date");}
        local=getSharedPreferences("library",MODE_PRIVATE);
        try {
            library=new Library(Reports.read(getAssets().open("stages.json")),
                local.getString("saved","[]"),local.getString("progress","{}"));
        } catch(Exception e) {toast("暂时无法读取收藏与练习");}
        reports=new Reports(this);
    }
    private void go(int page,int filter) {
        screen=page;tab=filter;limit=30;render();scroller.scrollTo(0,0);
    }
    private TextView button(String label,View.OnClickListener click) {
        TextView t=text(label,14,GREEN,true);
        t.setGravity(Gravity.CENTER);t.setMinHeight(dp(44));pad(t,6,4,6,4);
        t.setBackgroundResource(android.R.drawable.list_selector_background);
        t.setOnClickListener(click);
        return t;
    }
    private void note(String value) {
        TextView t=text(value,14,MUTED,false);pad(t,3,5,3,16);t.setLineSpacing(dp(3),1);list.addView(t);
    }
    private void menu(LinearLayout host,String[] labels,int index,boolean nav) {
        host.removeAllViews();
        host.setVisibility(labels.length==0?View.GONE:View.VISIBLE);
        int[] icons={R.drawable.today,R.drawable.news,R.drawable.school,R.drawable.mine};
        for(int i=0;i<labels.length;i++) {
            int n=i;
            boolean active=i==index;
            TextView b=button(labels[i],v->{if(nav) go(n,0);else go(screen,n);});
            int color=active?(nav?GREEN:WHITE):MUTED;
            b.setTextColor(color);
            b.setBackground(round(active?(nav?MINT:INK):(nav?WHITE:0xffebeae5),nav?16:22));
            b.setSelected(active);
            if(nav) {
                Drawable d=getDrawable(icons[i]).mutate();d.setTint(color);
                b.setCompoundDrawablesWithIntrinsicBounds(null,d,null,null);
                b.setCompoundDrawablePadding(dp(3));pad(b,0,7,0,7);b.setTextSize(13);
            }
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,WRAP,1);
            if(i>0) lp.leftMargin=dp(5);
            host.addView(b,lp);
        }
    }
    private static String today() {return Feed.day(Sync.now()).toString();}
    private void render() {
        if(isDestroyed() || isFinishing()) return;
        heading.setText(PAGES[screen]);
        menu(navigation,PAGES,screen,true);
        String[][] labels={{},{"B 站","官方","额度","未读"},{"今日发布","全部","本地日报"},{"收藏","学习进度","订阅"}};
        menu(tabs,labels[screen],tab,false);
        list.removeAllViews();
        status.setText(screen==0?Feed.day(Sync.now()).format(DateTimeFormatter.ofPattern("M 月 d 日  EEEE",Locale.CHINA)):
            screen==1?((tab==1?webBusy:busy)?"正在更新…":"北京时间"):screen==2?(tab==2?"本机日报":"学校在线"):"仅本机 · 0.2.1");
        if(screen==0) {
            section("今日投稿"); videos(true);
            section("公文通"); campus(true);
            section("官方动态"); official(true);
            section("今日一招");
            if(library!=null) lesson(daily(false),true);
        } else if(screen==1) {
            if(tab==1) official(false);else videos(false);
        } else if(screen==2) campus(false);
        else if(tab==2) {
            section("B 站 · 三个合集");
            for(Feed f:Feed.ALL) note(f.author+"   /   "+f.series);
            list.addView(button("管理提醒与测试通知",v->settings()));
            section("官方动态 · 前台更新");
            officialState();
            note("官方动态每小时尝试刷新，手动刷新间隔至少 1 分钟。额度以官方说明和个人用量页为准。");
        } else if(library==null) note("暂时无法读取本机数据");
        else if(tab==0) bookmarks();
        else learning();
    }
    private void officialState() {
        for(int i=0;i<3;i++) {
            String key="official:"+i;
            long ok=prefs.getLong(key+":ok",0);
            note(Official.NAMES[i]+"  ·  "+(prefs.contains(key+":error")?"暂未更新  ":"")+
                (ok>0?Feed.day(ok)+" "+time(ok):"等待同步"));
        }
    }
    private void official(boolean home) {
        int count=0;
        StringJoiner failed=new StringJoiner("、");
        for(int i=0;i<3;i++) if(prefs.contains("official:"+i+":error")) failed.add(Official.NAMES[i]);
        if(failed.length()>0) note(failed+" 暂未更新，保留上次内容");
        for(JSONObject row:Official.load(prefs)) {
            if(home && !today().equals(Feed.day(row.optLong("time")).toString())) continue;
            if(!home && count==limit) {more();break;}
            article(row,false);count++;
        }
        if(count==0) note(webBusy?"正在检查官方来源…":home?"今天暂未读到官方更新":"暂未获取更新，可稍后刷新");
        if(home) list.addView(button("全部官方动态  ›",v->go(1,1)));
    }
    private void more() {list.addView(button("显示更多",v->{limit+=30;render();}));}
    private void videos(boolean home) {
        long latest=0;
        int failed=0;
        for(Feed f:Feed.ALL) {
            latest=Math.max(latest,prefs.getLong("ok"+f.seed,0));
            if(prefs.contains("err"+f.seed)) failed++;
        }
        if(failed>0) list.addView(button(failed+" 个合集暂未更新 · 查看详情",v->settings()));
        int shown=0;
        LocalDate previous=null,dayNow=Feed.day(Sync.now());
        for(Feed.Video v:Sync.load(this)) {
            boolean read=prefs.getBoolean("read:"+v.bv,false);
            LocalDate day=Feed.day(v.published);
            if(home && !day.equals(dayNow) || tab==2 && v.signal==null || tab==3 && read) continue;
            if(!home && shown==limit) {more();break;}
            if(!home && !day.equals(previous)) {
                section(day.equals(dayNow)?"今天":day.equals(dayNow.minusDays(1))?"昨天":day.toString());
                previous=day;
            }
            list.addView(card(v,read));
            shown++;
        }
        if(shown==0) note(latest==0?(failed>0?"请检查网络后刷新":"正在读取三个合集…"):
            home?"今天暂未读到新投稿":tab==2?"最近没有明确的额度线索":tab==3?"已读完全部投稿":"还没有投稿");
        if(home) list.addView(button("查看全部投稿  ›",v->go(1,0)));
        else if(shown>0) note("每个合集保留最近 20 条 · 额度以官方和账号用量为准");
    }
    private LinearLayout panel() {
        LinearLayout box=column();
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(FULL,WRAP);
        lp.bottomMargin=dp(12);box.setLayoutParams(lp);
        pad(box,16,15,16,6);
        GradientDrawable bg=round(WHITE,18);bg.setStroke(1,0xffe3e4df);
        box.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf(0x19000000),bg,null));
        return box;
    }
    private void headline(LinearLayout box,String value) {
        TextView t=text(value,17,INK,true);t.setLineSpacing(dp(3),1);pad(t,0,9,0,10);
        box.addView(t);
    }
    private void star(LinearLayout bar,String key,JSONObject row,String seed) {
        if(library==null) return;
        boolean saved=library.saved.containsKey(key);
        TextView b=button(saved?"★ 已收藏":"☆ 收藏",v->{
            library.toggle(key,row,seed);
            local.edit().putString("saved",library.serialize()).apply();
            toast(saved?"已取消收藏":"已收藏到「我的」");
            render();
        });
        if(saved) b.setTextColor(RUST);
        grow(bar,b);
    }
    private void bookmarks() {
        List<JSONObject> rows=new ArrayList<>(library.saved.values());
        Collections.reverse(rows);
        if(rows.isEmpty()) note("还没有收藏。点投稿、官方动态、公文或练习下方的「☆ 收藏」，以后就能在这里找到。");
        int count=0;
        for(JSONObject entry:rows) {
            if(count++==limit) {more();break;}
            JSONObject item=entry.optJSONObject("item");
            if(item==null) continue;
            String key=entry.optString("key");
            if(key.startsWith("video:")) {
                for(Feed feed:Feed.ALL) if(feed.seed.equals(entry.optString("feed"))) try {
                    Feed.Video v=new Feed.Video(feed,item);
                    list.addView(card(v,prefs.getBoolean("read:"+v.bv,false)));
                } catch(JSONException ignored) {}
            } else if(key.startsWith("tip:")) lesson(item,false);
            else article(item,key.startsWith("campus:"));
        }
    }
    private void web(String url,boolean campus) {
        if(!(campus?Campus.valid(url):Official.valid(url))) {toast("链接格式不受支持");return;}
        if(campus && (school.contains("snapshot") || school.contains("tried"))) {
            startActivity(new Intent(this,SchoolPage.class).putExtra("article",url));return;
        }
        try {startActivity(new Intent(Intent.ACTION_VIEW,Uri.parse(url)));}
        catch(ActivityNotFoundException | SecurityException unavailable) {toast("没有可用的浏览器");}
    }
    private void article(JSONObject row,boolean campus) {
        LinearLayout box=panel(),bar=row();
        String date=campus?row.optString("date"):Feed.day(row.optLong("time")).toString();
        String title=row.optString("title"),url=row.optString("url"),summary=row.optString("summary");
        box.addView(text(row.optString("source")+"   ·   "+date,13,GREEN,true));
        headline(box,title);
        if(!summary.isEmpty() && !summary.equals(title)) {
            TextView hint=text(summary,14,MUTED,false);
            hint.setMaxLines(3);hint.setEllipsize(android.text.TextUtils.TruncateAt.END);
            hint.setLineSpacing(dp(3),1);box.addView(hint);
        }
        String open=campus?"学校原文":"官方原文";
        box.setOnClickListener(v->{
            if(summary.isEmpty()) web(url,campus);
            else new AlertDialog.Builder(this).setTitle(title).setMessage(summary)
                .setPositiveButton(open,(d,i)->web(url,campus)).setNegativeButton("关闭",null).show();
        });
        star(bar,(campus?"campus:":"official:")+url,row,"");
        grow(bar,button(open+"  ↗",v->web(url,campus)));
        box.addView(bar);list.addView(box);
    }
    private void chapters(Feed.Video v) {
        AlertDialog dialog=new AlertDialog.Builder(this).setTitle("视频章节").setMessage("正在读取公开章节…")
            .setNegativeButton("取消",null).show();
        PLAYER.execute(()->{
            SortedMap<Integer,String> points;
            try {points=Chapters.fetch(v);}
            catch(Exception e) {points=null;}
            SortedMap<Integer,String> result=points;
            runOnUiThread(()->{
                if(!dialog.isShowing() || isDestroyed() || isFinishing()) return;
                dialog.dismiss();
                if(result==null || result.isEmpty()) {
                    toast(result==null?"章节获取失败，可打开原视频":"这条视频没有公开章节");return;
                }
                List<Integer> starts=new ArrayList<>(result.keySet());
                String[] labels=new String[starts.size()];
                for(int i=0;i<labels.length;i++) {
                    int s=starts.get(i);
                    labels[i]=String.format(Locale.ROOT,"%02d:%02d   %s",s/60,s%60,result.get(s));
                }
                new AlertDialog.Builder(this).setTitle("选择章节 · 打开 B 站").setItems(labels,(d,i)->{
                    if(OpenVideo.launch(this,v.bv,v.aid,starts.get(i))) OpenVideo.read(this,v.bv);
                }).show();
            });
        });
    }
    private void pick() {
        Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE,true);
        try {startActivityForResult(i,24);}
        catch(ActivityNotFoundException e) {toast("无法打开文件选择器");}
    }
    @Override protected void onActivityResult(int request,int result,Intent data) {
        super.onActivityResult(request,result,data);
        if(request==25 && result==RESULT_OK) {
            if(School.LOGIN.equals(school.getString("error","")))
                school.edit().remove("tried").apply();
            checkCampus();return;
        }
        if(request!=24 || result!=RESULT_OK || data==null) return;
        ArrayList<Uri> uris=new ArrayList<>();
        ClipData clip=data.getClipData();
        if(clip==null) uris.add(data.getData());
        else for(int i=0;i<clip.getItemCount();i++) uris.add(clip.getItemAt(i).getUri());
        if(uris.size()>31) {toast("每次最多选 31 份日报");return;}
        loadReports(uris,null,null);
    }
    private void loadReports(List<Uri> uris,String target,String remove) {
        importing=true;reportError=null;
        Context app=getApplicationContext();
        Reports.WORK.execute(()->{
            int imported=0;
            String choice=target;
            if(remove!=null) reports.remove(remove);
            for(Uri uri:uris) {
                try {
                    String day=reports.add(app,uri);
                    if(choice==null || day.compareTo(choice)>0) choice=day;
                    imported++;
                } catch(Exception | StackOverflowError invalid) { /* keep previous report */ }
            }
            List<String> days=reports.dates();
            Campus first=null,chosen=null;
            try {
                if(!days.isEmpty()) {
                    first=reports.load(days.get(0));
                    chosen=choice==null || !days.contains(choice) || choice.equals(first.date)?first:reports.load(choice);
                }
            } catch(Exception ignored) {}
            Campus recent=first,view=chosen;
            int count=imported;
            runOnUiThread(()->{
                if(isDestroyed() || isFinishing()) return;
                importing=false;dates=days;latest=recent;selected=view;
                wanted=view==null?null:view.date;
                if(!days.isEmpty() && view==null) reportError="读取失败，请重新导入日报";
                if(count<uris.size()) reportError=(uris.size()-count)+" 份未导入，请检查 JSON 格式、链接和采集记录";
                if(count>0) {toast("已导入 "+count+" 份日报");if(screen==2) tab=2;archiveAll=false;}
                render();
            });
        });
    }
    private boolean checking,archiveAll;
    private SharedPreferences school;
    private final SharedPreferences.OnSharedPreferenceChangeListener schoolChange=(p,k)->render();
    @Override protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        if(SchoolSync.OPEN.equals(i.getAction())) go(2,1);
    }
    private void checkCampus() {
        if(checking) return;
        checking=true;render();
        Context app=getApplicationContext();
        long generation=school.getLong("generation",0);
        SchoolSync.WORK.execute(()->{
            String result=SchoolSync.check(app,true,generation);
            runOnUiThread(()->{
                checking=false;
                if(isDestroyed() || isFinishing()) return;
                SchoolJob.schedule(this);
                if(!result.isEmpty()) toast(result);
                render();
            });
        });
    }
    private void clearOnline() {
        new AlertDialog.Builder(this).setTitle("断开公文通？")
            .setMessage("停止定时检查并清除 Tern 内学校网页的登录状态和在线列表。保留手动导入的日报和已收藏的条目。")
            .setNegativeButton("取消",null).setPositiveButton("断开",(d,i)->{
                SchoolSync.clear(this);
                try {
                    android.webkit.WebStorage.getInstance().deleteAllData();
                    android.webkit.CookieManager.getInstance().removeAllCookies(ok->toast("已断开学校连接"));
                } catch(RuntimeException e) {toast("已停止检查，请确认系统 WebView 状态");}
                render();
            }).show();
    }
    private void toggleSchool() {
        if(school.getBoolean("automatic",false)) {
            school.edit().putBoolean("automatic",false).apply();SchoolJob.schedule(this);render();return;
        }
        new AlertDialog.Builder(this).setTitle("开启低频检查？")
            .setMessage("请先确认学校允许个人定时查看。周一至周五 8 至 20 点，每次至少间隔两小时，只读取列表首页。系统可能延迟检查。需要验证或访问受限时暂停。通知只显示数量。")
            .setNegativeButton("取消",null).setPositiveButton("开启",(d,i)->{
                school.edit().putBoolean("automatic",true).apply();
                if(!SchoolJob.schedule(this)) {
                    school.edit().putBoolean("automatic",false).apply();
                    toast("未能启动后台检查");
                }
                render();
            }).show();
    }
    private void openSchool() {
        new AlertDialog.Builder(this).setTitle("打开校方网页")
            .setMessage("请核对顶部域名，只在学校页面完成验证。Tern 不代填或保存学号、手机号和验证码。检查列表时会使用本机内置浏览器的有效登录状态。可随时断开。")
            .setNegativeButton("取消",null).setPositiveButton("继续",(d,i)->
                startActivityForResult(new Intent(this,SchoolPage.class),25)).show();
    }
    private void campus(boolean home) {
        if(!home && tab==2) {archive(false);return;}
        boolean auto=school.getBoolean("automatic",false);
        boolean paused=school.getBoolean("paused",false);
        String error=school.getString("error","");
        JSONObject snapshot;
        try {snapshot=SchoolSync.previous(school);}
        catch(JSONException e) {note("缓存无法读取，请断开后重新连接");list.addView(button("断开连接",v->clearOnline()));return;}
        long at=snapshot.optLong("at");
        boolean current=at>0 && Feed.day(at).toString().equals(today());
        if(!home) {
            LinearLayout controls=row();
            grow(controls,button(checking?"正在检查…":"检查列表",v->checkCampus()));
            grow(controls,button("校方网页 ↗",v->openSchool()));
            list.addView(controls);
            if((at>0 && !paused) || auto) {
                list.addView(button(auto?"关闭自动检查":"开启自动检查",v->toggleSchool()));
                if(auto && !Alerts.available(this,SchoolSync.CHANNEL)) {
                    list.addView(button("通知未开启 · 系统设置",v->startActivity(
                        new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                            .putExtra(Settings.EXTRA_APP_PACKAGE,getPackageName()))));
                }
            }
            if(auto) note(paused?"自动检查已暂停，手动检查成功后恢复":"自动检查已开启 · 周一至周五 8 至 20 点");
        }
        if(!error.isEmpty()) note(error+(at>0?"。可在「全部」查看上次成功结果。":""));
        if(home && !current && latest!=null && (at==0 || today().equals(latest.date))) {
            archive(true);
            list.addView(button("进入在线公文通  ›",v->go(2,0)));
            return;
        }
        if(at==0) {
            if(!home) note("点「检查列表」读取公文通首页。校外如需验证，点「校方网页」，登录后返回检查。首次读取静默，定时检查默认关闭。已有 JSON 文件可在「本地日报」中导入。");
            else note("尚未连接在线列表");
        } else {
            note("上次成功  "+Feed.day(at)+" "+time(at)+(current?"":" · 非今日数据"));
            boolean all=!home && tab==1;
            JSONArray rows=snapshot.optJSONArray("rows");
            int count=0,hidden=0;
            List<JSONObject> display=new ArrayList<>();
            for(int i=0;rows!=null && i<rows.length();i++) {
                JSONObject r=rows.optJSONObject(i);
                if(r==null || !Campus.valid(r.optString("url"))) continue;
                if(!all && !today().equals(r.optString("date"))) continue;
                count++;
                if(!all && Campus.collapse(r.optString("title"),"")) hidden++;
                else display.add(r);
            }
            if(all) section("最近列表 · "+count+" 条");
            else if((current && error.isEmpty()) || count>0)
                section("已读到今日发布 "+count+" 条"+(hidden>0?" · 收起 "+hidden+" 条":""));
            for(JSONObject r:display) article(r,true);
            if(!home) note("仅检查列表首页，按标题收起明确无关的内容。点「全部」也能查看收起项。");
        }
        if(home) list.addView(button(at==0?"连接公文通  ›":"查看全部公文  ›",v->go(2,at==0?0:1)));
        else list.addView(button("断开并清除在线数据",v->clearOnline()));
    }
    private void archive(boolean home) {
        Campus report=home?latest:selected;
        if(!home) {
            LinearLayout options=row();
            if(!importing) {
                grow(options,button("导入日报",v->pick()));
                if(!dates.isEmpty()) grow(options,button("历史日期",v->
                    new AlertDialog.Builder(this).setTitle("选择日报").setItems(dates.toArray(new String[0]),
                        (d,i)->{loadReports(Collections.emptyList(),dates.get(i),null);go(2,2);}).show()));
                if(report!=null) grow(options,button("移除",v->
                    new AlertDialog.Builder(this).setTitle("移除 "+report.date+" 的本机副本？")
                        .setMessage("保留原文件和单独收藏的通知。").setNegativeButton("取消",null)
                        .setPositiveButton("移除",(d,i)->{loadReports(Collections.emptyList(),null,report.date);render();}).show()));
            }
            list.addView(options);
            if(report!=null && report.known) list.addView(button(archiveAll?"只看本期新增":"查看本期全部",v->{
                archiveAll=!archiveAll;limit=30;render();
            }));
            if(reportError!=null) note(reportError);
        }
        if(importing) {note("正在读取本机日报…");return;}
        if(report==null || home && !today().equals(report.date)) {
            note(home?(report==null?"尚未导入本机日报":"今天尚未导入 · 最近一期 "+report.date):
                "将电脑端的公文通日报 JSON 文件传到手机，再点「导入日报」。可多选，每份最多 4 MB。同一天重新导入会更新本机副本。");
        } else {
            int hidden=report.added-report.visible.size();
            section(report.date+"   ·   "+(report.known?"新增 "+report.added+" 条"+(hidden==0?"":"，收起 "+hidden+" 条"):"新增数量未知"));
            boolean all=!home && (archiveAll || !report.known);
            if(!report.known) note(home?"缺少新增标记，请查看本期全部":"缺少新增标记，显示整期通知");
            if(all) note("本期共 "+report.all.size()+" 条，包含已收起的通知");
            int count=0;
            for(JSONObject row:(all?report.all:report.visible)) {
                if(all && count++==limit) {more();break;}
                article(row,true);
            }
        }
        if(home) list.addView(button(report==null?"导入公文通日报  ›":"查看整期公文  ›",v->{
            if(latest!=null && selected!=latest) {selected=latest;wanted=latest.date;}
            archiveAll=true;go(2,2);
            if(report==null) pick();
        }));
        else note("同日导入会更新本机副本。日报和收藏仅保存在这台手机。仅收起明确无关的新增，原文访问可能需要校园网或登录。");
    }
    private JSONObject daily(boolean advance) {
        JSONObject l=library.recommend(today(),advance);
        local.edit().putString("progress",library.progress.toString()).apply();
        return l;
    }
    private void learning() {
        int learned=0;
        for(JSONObject l:library.lessons) if("learned".equals(library.mark(l))) learned++;
        section("已学 "+learned+" / "+library.lessons.size()+"   ·   点标题开始练习");
        String previous="";
        for(JSONObject l:library.lessons) {
            String stage=l.optString("stage");
            if(!stage.equals(previous)) {section(stage);previous=stage;}
            TextView b=button(markLabel(l)+"   "+l.optJSONObject("tip").optString("title"),v->practice(l));
            b.setGravity(Gravity.START|Gravity.CENTER_VERTICAL);
            list.addView(b);
        }
    }
    private String markLabel(JSONObject l) {
        String mark=library.mark(l);
        return "learned".equals(mark)?"已学":"retry".equals(mark)?"再练":"待学";
    }
    private void lesson(JSONObject l,boolean home) {
        JSONObject tip=l.optJSONObject("tip");
        LinearLayout box=panel(),bar=row();
        box.addView(text(l.optString("stage")+"   ·   "+markLabel(l),13,RUST,true));
        headline(box,tip.optString("title"));
        box.addView(text(tip.optString("scene"),15,MUTED,false));
        box.setOnClickListener(v->practice(l));
        star(bar,"tip:"+l.optString("id"),l,"");
        if(home) grow(bar,button("换一招",v->{daily(true);render();}));
        grow(bar,button("练习  ›",v->practice(l)));
        box.addView(bar);list.addView(box);
    }
    private void mark(JSONObject l,String value) {
        library.set(l.optString("id"),value);
        local.edit().putString("progress",library.progress.toString()).apply();
        render();
    }
    private void practice(JSONObject l) {
        JSONObject tip=l.optJSONObject("tip");
        LinearLayout content=column();pad(content,22,14,22,0);
        String prompt=tip.optString("prompt");
        content.addView(text("1. "+tip.optString("first")+"\n2. "+tip.optString("second")+
            "\n\n"+l.optString("example")+"\n\n"+prompt,16,INK,false));
        content.addView(button("复制提示词",v->{
            getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("提示词",prompt));
            if(Build.VERSION.SDK_INT<33) toast("已复制");
        }));
        ScrollView sheet=new ScrollView(this);sheet.addView(content);
        new AlertDialog.Builder(this).setTitle(tip.optString("title")).setView(sheet)
            .setNeutralButton("关闭",null).setNegativeButton("再练一次",(d,i)->mark(l,"retry"))
            .setPositiveButton("已学会",(d,i)->mark(l,"learned")).show();
    }
    private void section(String label) {
        TextView t=text(label,14,MUTED,true);
        pad(t,3,8,0,10);list.addView(t);
    }
    private View card(Feed.Video v, boolean read) {
        LinearLayout box=panel();
        LinearLayout meta=row();
        TextView source=text(v.feed.author,13,INK,true);
        grow(meta,source);
        TextView time=text((screen==3?Feed.day(v.published)+" ":"")+time(v.published)+duration(v.seconds),12,MUTED,false);
        meta.addView(time);
        box.addView(meta);
        TextView headline=text(v.title,17,read?MUTED:INK,true);
        headline.setLineSpacing(dp(3),1); pad(headline,0,9,0,10);
        box.addView(headline);
        LinearLayout bottom=row();
        boolean quota=v.signal!=null;
        TextView tag=text(quota?"额度线索 · 待核实":v.feed.series,12,quota?RUST:GREEN,true);
        tag.setBackground(round(quota?PEACH:MINT,7));pad(tag,8,4,8,4);
        box.addView(tag);
        star(bottom,"video:"+v.bv,v.raw,v.feed.seed);
        grow(bottom,button("章节",view->chapters(v)));
        View.OnClickListener watch=view->{
            if (OpenVideo.launch(this,v.bv,v.aid)) {
                OpenVideo.read(this,v.bv);
                headline.setTextColor(MUTED);
            }
        };
        grow(bottom,button("打开 B 站 ↗",watch));box.addView(bottom);
        box.setOnClickListener(watch);
        box.setOnLongClickListener(view->{
            getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("B 站视频",VideoLinks.web(v.bv)));
            if (Build.VERSION.SDK_INT<33) toast("已复制原视频链接");
            return true;
        });
        return box;
    }
    private void requestNotifications() {
        prefs.edit().putBoolean("requested",true).apply();
        if (Build.VERSION.SDK_INT>=33) requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS},7);
    }
    private void settings() {
        LinearLayout body=column();pad(body,22,8,22,8);
        for (Feed f:Feed.ALL) {
            long at=prefs.getLong("ok"+f.seed,0);
            TextView t=text(f.author+" · "+f.series,15,INK,true);
            pad(t,0,10,0,2);body.addView(t);
            String err=prefs.getString("err"+f.seed,"");
            String detail=at>0?"上次成功 "+Feed.day(at)+" "+time(at):"等待首次同步";
            body.addView(text(err.isEmpty()?detail:err+" · "+detail,12,err.isEmpty()?MUTED:RUST,false));
        }
        TextView note=text("首次同步静默。后台约每 15 分钟检查，省电限制可能延迟提醒。长按投稿可复制链接。",13,MUTED,false);
        pad(note,0,18,0,10);body.addView(note);
        for (String key:new String[]{"quota","uploads"}) {
            Switch sw=new Switch(this);
            sw.setText(key.equals("quota")?"额度线索提醒":"普通新投稿提醒");
            sw.setTextSize(15);sw.setTextColor(INK);sw.setMinHeight(dp(48));
            sw.setChecked(prefs.getBoolean(key,true));
            sw.setOnCheckedChangeListener((button,enabled)->{
                prefs.edit().putBoolean(key,enabled).apply();
                scheduled=PollService.schedule(this);
                if (enabled && !scheduled) toast("后台检查未能启用");
            });
            body.addView(sw);
        }
        TextView permission=text("管理系统通知  ↗",14,RUST,true);
        if(!Alerts.available(this,"uploads")||!Alerts.available(this,"quota")) permission.setText("有通知权限未开启，前往设置  ↗");
        permission.setMinHeight(dp(46));permission.setGravity(Gravity.CENTER_VERTICAL);
        permission.setOnClickListener(v->{
            try {
                startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE,getPackageName()));
            } catch(ActivityNotFoundException e) {
                startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,Uri.parse("package:"+getPackageName())));
            }
        });
        body.addView(permission);
        ScrollView sheet=new ScrollView(this);sheet.addView(body);
        new AlertDialog.Builder(this).setTitle("订阅与提醒").setView(sheet)
            .setPositiveButton("完成",null).setNeutralButton("测试通知",(d,i)->{
                List<Feed.Video> posts=Sync.load(this);
                if(posts.isEmpty()) toast("请先同步到一条视频");
                else if(!prefs.getBoolean("uploads",true)&&!prefs.getBoolean("quota",true)) toast("请先开启一类提醒");
                else if (!Alerts.send(this,posts.get(0),true)) toast("请检查 Tern 系统通知权限");
                else toast("已发送，点通知打开最近的视频");
            }).show();
    }
    private int dp(int n) {return Math.round(n*getResources().getDisplayMetrics().density);}
    private void pad(View v,int l,int t,int r,int b) {v.setPadding(dp(l),dp(t),dp(r),dp(b));}
    private LinearLayout column() {
        LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.VERTICAL);return l;
    }
    private LinearLayout row() {
        LinearLayout l=new LinearLayout(this);l.setGravity(Gravity.CENTER_VERTICAL);return l;
    }
    private void grow(LinearLayout l,View v) {l.addView(v,new LinearLayout.LayoutParams(0,WRAP,1));}
    private TextView text(String value,float size,int color,boolean bold) {
        TextView t=new TextView(this);t.setText(value);t.setTextColor(color);t.setTextSize(size);
        if(bold) t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setIncludeFontPadding(false);
        return t;
    }
    private GradientDrawable round(int color,int radius) {
        GradientDrawable bg=new GradientDrawable();bg.setColor(color);bg.setCornerRadius(dp(radius));return bg;
    }
    private ImageButton action(int icon,String description,View.OnClickListener click) {
        ImageButton b=new ImageButton(this);
        b.setContentDescription(description);
        b.setImageResource(icon);
        b.setLayoutParams(new LinearLayout.LayoutParams(dp(48),dp(48)));
        b.setBackgroundResource(android.R.drawable.list_selector_background);
        b.setOnClickListener(click);return b;
    }
    private void toast(String text) { Toast.makeText(this,text,Toast.LENGTH_SHORT).show(); }
}
