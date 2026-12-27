package com.tern.mobile;

import android.app.job.*;
import android.content.*;
import android.os.*;
import java.util.concurrent.Future;

public final class PollService extends JobService {
    private static final int ID = 1201;
    static boolean schedule(Context c) {
        JobScheduler js = c.getSystemService(JobScheduler.class);
        SharedPreferences prefs = Sync.prefs(c);
        if (!prefs.getBoolean("uploads",true) && !prefs.getBoolean("quota",true)) {
            js.cancel(ID);
            return false;
        }
        if (js.getPendingJob(ID) != null) return true;
        JobInfo work = new JobInfo.Builder(ID,new ComponentName(c,PollService.class))
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            .setPeriodic(15 * 60_000L).setPersisted(true).build();
        return js.schedule(work) == JobScheduler.RESULT_SUCCESS;
    }
    private Future<?> task;
    private JobParameters running;
    @Override public boolean onStartJob(JobParameters job) {
        running = job;
        task = Sync.WORK.submit(() -> {
            try { Sync.check(getApplicationContext(),false); }
            finally {
                new Handler(Looper.getMainLooper()).post(() -> {
                    if (running == job) {
                        running = null;
                        jobFinished(job,false);
                    }
                });
            }
        });
        return true;
    }
    @Override public boolean onStopJob(JobParameters job) {
        running = null;
        if (task != null) task.cancel(true);
        return true;
    }
}
