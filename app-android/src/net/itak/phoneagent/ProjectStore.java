package net.itak.phoneagent;
import org.json.*;
import java.util.*;
/** KG2: Java face over the Rust projects store (pa-projects). */
public final class ProjectStore {
    private ProjectStore() {}
    public static final class Folder { public String id=""; public String name=""; }
    public static final class Project { public String id=""; public String name=""; public final List<Folder> folders=new ArrayList<>(); }
    public static List<Project> list() {
        List<Project> out=new ArrayList<>();
        try { String j=Core.nativeListProjects(); if(j==null||j.trim().isEmpty()) return out;
            JSONArray a=new JSONArray(j.trim());
            for(int i=0;i<a.length();i++){ JSONObject o=a.getJSONObject(i); Project p=new Project(); p.id=o.optString("id",""); p.name=o.optString("name","");
                JSONArray f=o.optJSONArray("folders"); if(f!=null) for(int k=0;k<f.length();k++){ JSONObject fo=f.getJSONObject(k); Folder fd=new Folder(); fd.id=fo.optString("id",""); fd.name=fo.optString("name",""); p.folders.add(fd);} out.add(p); }
        } catch(Exception e){ Core.nativeDiag("projects: list failed: "+e); } return out;
    }
    public static boolean create(String name){ return Core.nativeCreateProject("p"+System.currentTimeMillis(), name==null?"":name, System.currentTimeMillis()); }
    public static boolean createFolder(String pid,String name){ return Core.nativeCreateFolder(pid,"f"+System.currentTimeMillis(), name==null?"":name, System.currentTimeMillis()); }
    public static boolean rename(String pid,String name){ return Core.nativeRenameProject(pid,name==null?"":name,System.currentTimeMillis()); }
    public static boolean delete(String pid){ return Core.nativeDeleteProject(pid); }
    public static boolean deleteFolder(String pid,String fid){ return Core.nativeDeleteFolder(pid,fid); }
}
