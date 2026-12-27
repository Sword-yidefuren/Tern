package com.tern.mobile;

import android.content.Context;
import android.net.Uri;
import android.util.AtomicFile;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;

final class Reports {
    static final ExecutorService WORK=Executors.newSingleThreadExecutor();
    private final File root;
    Reports(Context app) {root=new File(app.getNoBackupFilesDir(),"reports");}
    static String read(InputStream input) throws IOException {
        if(input==null) throw new IOException();
        try(InputStream in=input; ByteArrayOutputStream out=new ByteArrayOutputStream()) {
            byte[] buf=new byte[16384];
            for(int n;(n=in.read(buf))!=-1;) {
                if(out.size()+n>4194304) throw new IOException();
                out.write(buf,0,n);
            }
            return out.toString(StandardCharsets.UTF_8.name());
        }
    }
    private AtomicFile file(String day) {
        if(!day.matches("[0-9]{4}-[0-9]{2}-[0-9]{2}")) throw new IllegalArgumentException();
        return new AtomicFile(new File(root,day+".json"));
    }
    List<String> dates() {
        TreeSet<String> result=new TreeSet<>(Collections.reverseOrder());
        String[] files=root.list();
        if(files!=null) for(String name:files)
            if(name.matches("[0-9]{4}-[0-9]{2}-[0-9]{2}\\.json(\\.bak)?")) result.add(name.substring(0,10));
        return new ArrayList<>(result);
    }
    Campus load(String day) throws Exception {
        Campus report=new Campus(read(file(day).openRead()));
        if(!day.equals(report.date)) throw new IOException();
        return report;
    }
    void remove(String day) {file(day).delete();}
    String add(Context app,Uri uri) throws Exception {
        if(uri==null || !"content".equals(uri.getScheme())) throw new IOException();
        String raw=read(app.getContentResolver().openInputStream(uri));
        Campus report=new Campus(raw);
        AtomicFile dest=file(report.date);
        FileOutputStream out=dest.startWrite();
        try {
            out.write(raw.getBytes(StandardCharsets.UTF_8));
            dest.finishWrite(out);
        } catch(IOException e) {dest.failWrite(out);throw e;}
        return report.date;
    }
}
