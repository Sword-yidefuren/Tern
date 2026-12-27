package com.tern.mobile;

import android.app.*;
import android.content.*;
import android.net.Uri;

final class Alerts {
    static void channels(Context c) {
        NotificationManager manager = c.getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel("quota","额度线索",NotificationManager.IMPORTANCE_HIGH));
        manager.createNotificationChannel(new NotificationChannel("uploads","普通新投稿",NotificationManager.IMPORTANCE_DEFAULT));
    }
    static boolean available(Context c, String channel) {
        NotificationManager m = c.getSystemService(NotificationManager.class);
        NotificationChannel ch = m.getNotificationChannel(channel);
        return m.areNotificationsEnabled() && ch != null && ch.getImportance() > NotificationManager.IMPORTANCE_NONE;
    }
    static boolean send(Context c, Feed.Video v, boolean test) {
        String channel = v.signal == null ? "uploads" : "quota";
        if (test) {
            if (!Sync.prefs(c).getBoolean(channel,true)) channel = channel.equals("uploads")?"quota":"uploads";
        }
        if (!available(c,channel)) return false;
        Intent open = new Intent(c,OpenVideo.class).setData(Uri.parse("tern://video/"+v.bv))
            .putExtra("bv",v.bv).putExtra("aid",v.aid);
        PendingIntent tap = PendingIntent.getActivity(c,0,open,PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        String label = test ? "Tern · 点击测试打开 B 站" :
            v.signal == null ? v.feed.author + " · " + v.feed.series : v.signal.split(":")[0] + " 额度线索 · 待核实";
        Notification notification = new Notification.Builder(c,channel)
            .setSmallIcon(R.drawable.notice).setContentTitle(label).setContentText(v.title)
            .setStyle(new Notification.BigTextStyle().bigText(v.title))
            .setAutoCancel(true).setContentIntent(tap).build();
        try {
            c.getSystemService(NotificationManager.class).notify(test?"test":v.bv,1,notification);
            return true;
        } catch (SecurityException denied) { return false; }
    }
}
