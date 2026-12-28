package com.tern.mobile;

import android.app.job.*;
import android.content.*;
import android.os.*;
import java.util.concurrent.Future;

public final class SchoolJob extends JobService {
    private static final int ID=1202;
    static boolean schedule(Context c) {
        JobScheduler js=c.getSystemService(JobScheduler.class);
        if(!SchoolSync.automatic(SchoolSync.data(c))) {
            js.cancel(ID);
            return false;
        }
        if(js.getPendingJob(ID)!=null) return true;
        return js.schedule(new JobInfo.Builder(ID,new ComponentName(c,SchoolJob.class))
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).setPersisted(true)
            .setPeriodic(60*60_000L).build())==JobScheduler.RESULT_SUCCESS;
    }
    private Future<?> running;
    private JobParameters active;
    @Override public boolean onStartJob(JobParameters params) {
        SharedPreferences p=SchoolSync.data(this);
        if(!SchoolSync.automatic(p) || !School.due(p.getLong("tried",0),Sync.now(),false)) return false;
        long generation=p.getLong("generation",0);
        active=params;
        running=SchoolSync.WORK.submit(()->{
            try {SchoolSync.check(getApplicationContext(),false,generation);}
            finally {
                new Handler(Looper.getMainLooper()).post(()->{
                    if(active==params) {
                        active=null;
                        jobFinished(params,false);
                        if(!SchoolSync.automatic(p)) schedule(this);
                    }
                });
            }
        });
        return true;
    }
    @Override public boolean onStopJob(JobParameters params) {
        active=null;
        if(running!=null) running.cancel(true);
        return true;
    }
}
