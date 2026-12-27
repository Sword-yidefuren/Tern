package com.tern.mobile;

import android.app.Activity;
import android.content.*;
import android.net.Uri;
import android.os.Bundle;
import android.widget.Toast;

/** Internal notification destination. Only accept video identifiers, never arbitrary URLs. */
public final class OpenVideo extends Activity {
    static void read(Context c, String bv) {
        Sync.prefs(c).edit().putBoolean("read:"+bv,true).apply();
    }
    static boolean launch(Activity a, String bv, long aid) {
        return launch(a,bv,aid,-1);
    }
    static boolean launch(Activity a,String bv,long aid,int start) {
        if (!Feed.valid(bv)) return false;
        if (VideoLinks.open(bv,aid,start,(url,pkg)->attempt(a,url,pkg))) return true;
        String web = VideoLinks.web(bv)+(start<0?"":"?t="+start);
        ClipboardManager manager = a.getSystemService(ClipboardManager.class);
        manager.setPrimaryClip(ClipData.newPlainText("B 站视频",web));
        Toast.makeText(a,"无法打开，已复制原视频链接",Toast.LENGTH_LONG).show();
        return false;
    }
    private static boolean attempt(Activity a, String link, String pkg) {
        Intent i = new Intent(Intent.ACTION_VIEW,Uri.parse(link)).setPackage(pkg);
        try { a.startActivity(i); return true; }
        catch (ActivityNotFoundException | SecurityException e) { return false; }
    }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        String bv = getIntent().getStringExtra("bv");
        if (launch(this,bv,getIntent().getLongExtra("aid",0))) read(this,bv);
        finish();
    }
}
