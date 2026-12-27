package com.tern.mobile;

final class VideoLinks {
    interface Launcher {
        boolean tryOpen(String url, String packageName);
    }

    static String web(String bv) { return "https://www.bilibili.com/video/" + bv + "/"; }

    // Domain-scoped fallback also supports clients that only handle HTTPS app links.
    static boolean open(String bv, long aid, Launcher launcher) {
        if (!Feed.valid(bv)) return false;
        String url = web(bv);
        for (String pkg : new String[]{"tv.danmaku.bili","com.bilibili.app.in","tv.danmaku.bilibilihd"}) {
            if (aid > 0 && launcher.tryOpen("bilibili://video/"+aid, pkg)) return true;
            if (launcher.tryOpen(url,pkg)) return true;
        }
        return launcher.tryOpen(url,null);
    }
}
