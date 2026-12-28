package com.tern.mobile;

import android.app.Activity;
import android.graphics.*;
import android.os.*;
import android.view.*;
import android.webkit.*;
import android.widget.*;
import java.io.ByteArrayInputStream;

/** Internal, user-opened school browser. No JavaScript bridge or form inspection. */
public final class SchoolPage extends Activity {
    private WebView browser;
    private TextView location;
    private boolean blocked;
    private void stop(String message) {
        blocked=true;
        browser.stopLoading();
        browser.setVisibility(View.GONE);
        location.setText(message);
    }
    private void refuse(String url) {
        String domain=School.host(url);
        stop("已停止跳转"+(domain.isEmpty()?"":" · "+domain)+
            "\n此地址不在已确认的学校 HTTPS 入口内。请先通过学校提供的方式连接，再返回刷新。");
    }
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        String article=getIntent().getStringExtra("article");
        if(article!=null && !Campus.valid(article)) {finish();return;}
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        LinearLayout root=new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setFitsSystemWindows(true);
        int gap=Math.round(getResources().getDisplayMetrics().density*12);
        location=new TextView(this);
        location.setTextSize(15);location.setTextColor(0xff286254);
        location.setPadding(gap,gap,gap,gap);
        root.addView(location);
        LinearLayout bar=new LinearLayout(this);
        Button exit=new Button(this);exit.setText("返回");
        exit.setOnClickListener(v->finish());
        bar.addView(exit,new LinearLayout.LayoutParams(0,-2,1));
        if(article==null) {
            Button done=new Button(this);done.setText("已验证，返回检查");
            done.setOnClickListener(v->{setResult(RESULT_OK);finish();});
            bar.addView(done,new LinearLayout.LayoutParams(0,-2,2));
        }
        root.addView(bar);
        try {browser=new WebView(this);}
        catch(RuntimeException e) {Toast.makeText(this,"请检查系统 WebView",Toast.LENGTH_LONG).show();finish();return;}
        root.addView(browser,new LinearLayout.LayoutParams(-1,0,1));
        setContentView(root);
        WebSettings settings=browser.getSettings();
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setCacheMode(WebSettings.LOAD_NO_CACHE);
        settings.setDomStorageEnabled(true);
        // Required for interactive authentication. No JS interface, local files, custom
        // schemes or arbitrary destinations. Never evaluate scripts in the login page.
        settings.setJavaScriptEnabled(true);
        CookieManager.getInstance().setAcceptThirdPartyCookies(browser,false);
        browser.setWebViewClient(new WebViewClient(){
            @Override public boolean shouldOverrideUrlLoading(WebView view,WebResourceRequest request) {
                String url=request.getUrl().toString();
                if(!blocked && School.allowed(url)) return false;
                if(request.isForMainFrame()) refuse(url);
                return true;
            }
            @Override public WebResourceResponse shouldInterceptRequest(WebView view,WebResourceRequest request) {
                String url=request.getUrl().toString();
                if(School.allowed(url)) return null;
                if(request.isForMainFrame()) view.post(()->refuse(url));
                return new WebResourceResponse("text/plain","utf-8",new ByteArrayInputStream(new byte[0]));
            }
            @Override public void onPageStarted(WebView view,String url,Bitmap icon) {
                if(!School.allowed(url)) {refuse(url);return;}
                if(!blocked) location.setText(getString(R.string.school_origin,School.host(url)));
            }
            @Override public void onReceivedError(WebView view,WebResourceRequest request,WebResourceError error) {
                if(request.isForMainFrame() && !blocked) stop("学校页面未能加载，请确认当前网络允许访问。");
            }
        });
        browser.loadUrl(article==null?School.LIST:article);
    }
    @Override protected void onDestroy() {
        if(browser!=null) {
            ((ViewGroup)browser.getParent()).removeView(browser);
            browser.destroy();
        }
        super.onDestroy();
    }
}
