package net.itak.phoneagent;
import android.app.*;
import android.content.Context;
import android.view.*;
import android.widget.*;
import java.util.*;
/** KG2: Projects tab body. Lists real projects with folders and
 *  their threads, a working create path for projects and folders,
 *  and an assign picker that moves a thread into a project/folder. */
public final class ProjectsUi {
    private ProjectsUi() {}
    public interface Host { void rebuild(); void openThread(ChatStore.ThreadData t); }
    public static void build(Activity act, LinearLayout body, Host host) {
        List<ProjectStore.Project> projects = ProjectStore.list();
        List<ChatStore.ThreadData> threads = ChatStore.list(act);
        Button create = new Button(act); create.setText("New project");
        create.setOnClickListener(v -> nameDialog(act, "New project", "", name -> { if (ProjectStore.create(name)) host.rebuild(); else toast(act,"Could not create project"); }));
        body.addView(create);
        if (projects.isEmpty()) { TextView none=UiTheme.text(act,UiTheme.TEXT_BODY,UiTheme.COLOR_MUTED,false); none.setText("No projects yet."); body.addView(none); }
        for (ProjectStore.Project p : projects) {
            TextView head=UiTheme.text(act,UiTheme.TEXT_BODY,UiTheme.COLOR_TEXT,true); head.setText(p.name); body.addView(head);
            Button addFolder=new Button(act); addFolder.setText("New folder in "+p.name);
            addFolder.setOnClickListener(v -> nameDialog(act,"New folder","", name -> { if(ProjectStore.createFolder(p.id,name)) host.rebuild(); else toast(act,"Could not create folder"); }));
            body.addView(addFolder);
            Button assign=new Button(act); assign.setText("Add chat to "+p.name);
            assign.setOnClickListener(v -> assignDialog(act,p,null,threads,host));
            body.addView(assign);
            for (ChatStore.ThreadData t : threads) if (p.id.equals(t.projectId) && (t.folderId==null||t.folderId.isEmpty())) addThread(act,body,t,host);
            for (ProjectStore.Folder f : p.folders) {
                TextView fh=UiTheme.text(act,UiTheme.TEXT_SMALL,UiTheme.COLOR_MUTED,true); fh.setText("Folder: "+f.name); body.addView(fh);
                Button af=new Button(act); af.setText("Add chat to "+f.name);
                af.setOnClickListener(v -> assignDialog(act,p,f,threads,host)); body.addView(af);
                for (ChatStore.ThreadData t : threads) if (p.id.equals(t.projectId) && f.id.equals(t.folderId)) addThread(act,body,t,host);
            }
            Button del=new Button(act); del.setText("Delete project "+p.name);
            del.setOnClickListener(v -> { for(ChatStore.ThreadData t: ChatStore.list(act)) if(p.id.equals(t.projectId)) ChatStore.setProject(act,t.id,"",""); ProjectStore.delete(p.id); host.rebuild(); });
            body.addView(del);
        }
        // Unassigned section keeps every thread reachable.
        TextView un=UiTheme.text(act,UiTheme.TEXT_SMALL,UiTheme.COLOR_MUTED,true); un.setText("Unassigned chats"); body.addView(un);
        for (ChatStore.ThreadData t : threads) if (t.projectId==null||t.projectId.isEmpty()) addThread(act,body,t,host);
    }
    private static void addThread(Activity act, LinearLayout body, ChatStore.ThreadData t, Host host){ TextView row=UiTheme.text(act,UiTheme.TEXT_BODY,UiTheme.COLOR_TEXT,false); row.setText(t.title==null||t.title.isEmpty()?"New chat":t.title); row.setOnClickListener(v->host.openThread(t)); body.addView(row); }
    private static void assignDialog(Activity act, ProjectStore.Project p, ProjectStore.Folder f, List<ChatStore.ThreadData> threads, Host host){
        List<ChatStore.ThreadData> cand=new ArrayList<>(); List<String> labels=new ArrayList<>();
        for(ChatStore.ThreadData t:threads){ cand.add(t); labels.add(t.title==null?"New chat":t.title); }
        if(cand.isEmpty()){ toast(act,"No chats yet"); return; }
        new AlertDialog.Builder(act).setTitle("Add chat to "+p.name).setItems(labels.toArray(new String[0]),(d,w)->{ ChatStore.setProject(act,cand.get(w).id,p.id,f==null?"":f.id); host.rebuild(); }).show();
    }
    interface NameCb { void onName(String n); }
    static void nameDialog(Activity act,String title,String initial,NameCb cb){ EditText e=new EditText(act); e.setText(initial); new AlertDialog.Builder(act).setTitle(title).setView(e).setPositiveButton("Create",(d,w)->cb.onName(e.getText().toString())).setNegativeButton("Cancel",null).show(); }
    private static void toast(Context c,String m){ Toast.makeText(c,m,Toast.LENGTH_SHORT).show(); }
}
