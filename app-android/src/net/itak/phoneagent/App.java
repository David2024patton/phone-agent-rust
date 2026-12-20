package net.itak.phoneagent;

import android.app.Application;
import android.content.Context;

/**
 * The composition root. The Application owns the one ChatEngine,
 * so the loaded model session survives activity navigation: the
 * engine is built lazily here and is never freed when an activity
 * is destroyed. Activities ask App for the engine and use it; they
 * do not build their own.
 */
public class App extends Application {
    private ChatEngine engine;

    @Override
    public void onCreate() {
        super.onCreate();
        Core.setup(this);
        CatalogStore.refreshIfStale(this);
    }

    public static App get(Context ctx) {
        return (App) ctx.getApplicationContext();
    }

    /** The one shared engine, built on first use. */
    public synchronized ChatEngine engine() {
        if (engine == null) engine = new ChatEngine();
        return engine;
    }
}
