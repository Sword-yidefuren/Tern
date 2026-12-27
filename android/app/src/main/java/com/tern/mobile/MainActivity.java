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
import java.util.Locale;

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
        Alerts.channels(this);
        if (state != null) tab=state.getInt("tab");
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
        grow(title,text("AI 动态",27,INK,true));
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
        setContentView(page);
        if (Build.VERSION.SDK_INT>=33 && !prefs.contains("requested") &&
                !getSystemService(NotificationManager.class).areNotificationsEnabled()) {
            requestNotifications();
        }
    }
    @Override protected void onSaveInstanceState(Bundle state) {
        state.putInt("tab",tab); super.onSaveInstanceState(state);
    }
    @Override protected void onResume() {
        super.onResume();
        scheduled=PollService.schedule(this);
        render(); clock.post(check);
    }
    @Override protected void onPause() {
        clock.removeCallbacks(check); super.onPause();
    }
    private void sync(boolean manual) {
        if (busy) return;
        busy=true;
        status.setText("正在同步…");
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
                        if (manual) scroller.scrollTo(0,0);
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
    private void render() {
        tabs.removeAllViews(); list.removeAllViews();
        String[] labels={"全部投稿","额度线索","未读"};
        for(int i=0;i<labels.length;i++) {
            int n=i;
            TextView button=text(labels[i],14,tab==i?WHITE:MUTED,true);
            button.setGravity(Gravity.CENTER);
            button.setMinHeight(dp(42));
            button.setBackground(round(tab==i?INK:0xffebeae5,22));
            button.setSelected(tab==i);
            button.setOnClickListener(v->{tab=n;render();scroller.scrollTo(0,0);});
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,WRAP,1);
            if (i>0) lp.leftMargin=dp(8);
            tabs.addView(button,lp);
        }
        long latest=0;
        int failed=0;
        for(Feed f:Feed.ALL) {
            latest=Math.max(latest,prefs.getLong("ok"+f.seed,0));
            if(prefs.contains("err"+f.seed)) failed++;
        }
        status.setText(busy?"正在同步…": latest==0?"等待同步": time(latest)+" 更新 · 北京时间");
        if(failed>0) {
            TextView error=text(failed+" 个合集暂未更新 · 查看详情",13,RUST,true);
            pad(error,12,10,12,10); error.setBackground(round(PEACH,12));
            error.setOnClickListener(v->settings()); list.addView(error);
        }
        List<Feed.Video> videos=Sync.load(this);
        LocalDate today=Feed.day(Sync.now()), previous=null;
        int shown=0;
        for(Feed.Video v:videos) {
            boolean read=prefs.getBoolean("read:"+v.bv,false);
            if ((tab==1 && v.signal==null)||(tab==2 && read)) continue;
            LocalDate day=Feed.day(v.published);
            if (!day.equals(previous)) {
                String label=day.equals(today)?"今天":day.equals(today.minusDays(1))?"昨天":
                    day.format(DateTimeFormatter.ofPattern(day.getYear()==today.getYear()?"M 月 d 日":"yyyy 年 M 月 d 日",Locale.CHINA));
                if (previous==null && tab==0 && !day.equals(today) && failed==0) {
                    section("今天暂无新投稿");
                }
                section(label);
                previous=day;
            }
            list.addView(card(v,read));
            shown++;
        }
        if(shown==0) {
            TextView empty=text(latest==0 ? failed>0?"暂时无法同步，请检查网络后刷新":"正在读取三个合集…" :
                tab==1?"最近没有明确的额度线索":tab==2?"已读完全部投稿":"还没有投稿",15,MUTED,false);
            empty.setGravity(Gravity.CENTER);
            pad(empty,8,60,8,20);list.addView(empty);
        }
        if (shown>0) {
            TextView foot=text("每个合集保留最近 20 条 · 额度以官方和账号用量为准",12,MUTED,false);
            foot.setGravity(Gravity.CENTER);pad(foot,0,14,0,6);list.addView(foot);
        }
    }
    private void section(String label) {
        TextView t=text(label,14,MUTED,true);
        pad(t,3,8,0,10);list.addView(t);
    }
    private View card(Feed.Video v, boolean read) {
        LinearLayout box=column();
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(FULL,WRAP);
        lp.bottomMargin=dp(12);box.setLayoutParams(lp);
        pad(box,16,15,16,11);
        GradientDrawable bg=round(WHITE,18);
        bg.setStroke(1,0xffe3e4df);
        box.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf(0x19000000),bg,null));
        LinearLayout meta=row();
        TextView source=text(v.feed.author,13,INK,true);
        grow(meta,source);
        TextView time=text(time(v.published)+duration(v.seconds),12,MUTED,false);
        meta.addView(time);
        box.addView(meta);
        TextView headline=text(v.title,17,read?MUTED:INK,true);
        headline.setLineSpacing(dp(3),1); pad(headline,0,9,0,10);
        box.addView(headline);
        LinearLayout bottom=row();
        boolean quota=v.signal!=null;
        TextView tag=text(quota?"额度线索 · 待核实":v.feed.series,12,quota?RUST:GREEN,true);
        tag.setBackground(round(quota?PEACH:MINT,7));pad(tag,8,4,8,4);
        bottom.addView(tag);
        TextView go=text("打开 B 站  ↗",14,INK,true);
        go.setGravity(Gravity.END|Gravity.CENTER_VERTICAL);go.setMinHeight(dp(34));
        grow(bottom,go);box.addView(bottom);
        box.setOnClickListener(view->{
            if (OpenVideo.launch(this,v.bv,v.aid)) {
                OpenVideo.read(this,v.bv);
                headline.setTextColor(MUTED);
            }
        });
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
