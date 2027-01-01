import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/** A separate, synthetic 1.8.9-shaped game for end-to-end agent testing. */
public final class FakeGameMain {
    public static void main(String[] args) throws Exception {
        String testRoot = System.getenv("MOO_FAKE_ROOT");
        if (testRoot == null || !testRoot.equals(System.getenv("APPDATA"))
                || !testRoot.equals(System.getenv("LOCALAPPDATA"))) {
            throw new IllegalStateException("The fake game needs an isolated data directory");
        }
        Path session = Paths.get(testRoot, "MooClient", "session.status");
        Files.createDirectories(session.getParent());
        AtomicBoolean sessionActive = new AtomicBoolean(true);
        java.util.concurrent.atomic.AtomicReference<Throwable> heartbeatError = new java.util.concurrent.atomic.AtomicReference<>();
        Thread sessionHeartbeat = new Thread(() -> {
            while (sessionActive.get()) {
                try {
                    writeSession(session, true);
                    Thread.sleep(250);
                } catch (InterruptedException stopped) {
                    Thread.currentThread().interrupt();
                    break;
                } catch (Exception error) {
                    heartbeatError.set(error);
                    return;
                }
            }
        }, "Synthetic MooClient session");
        sessionHeartbeat.setDaemon(true);
        ave game = ave.A();
        game.h = new bew(1);
        game.h.C = true;
        game.h.K = 1.8f;
        game.f = new bdb();
        game.f.j.add(game.h);
        bde target = new bde(2);
        target.s = 1.0;
        target.u = 3.0;
        target.K = 1.8f;
        game.f.j.add(target);
        game.t.ai.h = true;
        game.r = true;

        Path status = Paths.get(testRoot, "MooClient", "bridge.status");
        long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
        boolean ready = false;
        while (System.nanoTime() < until) {
            if (Files.isRegularFile(status)) {
                String state = new String(Files.readAllBytes(status), StandardCharsets.UTF_8);
                if (state.contains("protocol=7\nstate=ready") && counter(state, "movement") == 3 && (counter(state, "modules") & 65) == 65
                        && counter(state, "world_ticks") > 0) {
                    ready = true;
                    break;
                }
            }
            Thread.sleep(25);
        }
        if (!ready) throw new AssertionError("Bridge never became ready without an active HUD");
        checkStopped(game, 0, "Startup with previously enabled switches");
        writeSession(session, true);
        sessionHeartbeat.start();
        until = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
        while (System.nanoTime() < until && game.h.y == 0.0f) {
            if (Files.isRegularFile(status)
                    && new String(Files.readAllBytes(status), StandardCharsets.UTF_8)
                    .contains("state=error_")) {
                throw new AssertionError("The bridge reported a mapping/tick error");
            }
            Thread.sleep(25);
        }
        if (!(game.h.y < 0.0f)) throw new AssertionError("Aim Assist did not turn the camera");
        game.gameThread.submit(() -> {
            if (game.t.aJ != 10f) throw new AssertionError("Fullbright was not applied");
            if (game.h.turns < 1) throw new AssertionError("Aim Assist bypassed vanilla setAngles");
            if (Math.abs(game.h.A - game.h.y) > 0.0001f
                    || Math.abs(game.h.B - game.h.z) > 0.0001f) {
                throw new AssertionError("Aim Assist left previous camera angles out of sync");
            }
        }).get();
        String firstStatus = "";
        until = System.nanoTime() + TimeUnit.SECONDS.toNanos(7);
        while (System.nanoTime() < until) {
            if (Files.isRegularFile(status)) {
                firstStatus = new String(Files.readAllBytes(status), StandardCharsets.UTF_8);
            }
            if (firstStatus.contains("state=ready") && counter(firstStatus, "aim_applied") >= 1) {
                break;
            }
            Thread.sleep(25);
        }
        if (!firstStatus.contains("state=ready") || counter(firstStatus, "pid") < 1
                || counter(firstStatus, "world_ticks") < 1
                || counter(firstStatus, "aim_applied") < 1) {
            throw new AssertionError("Bridge did not report a real camera delta: "
                    + firstStatus.replace('\n', ','));
        }

        checkCrosshair(game, target);
        game.gameThread.submit(() -> game.h.au = 10).get();
        until = System.nanoTime() + TimeUnit.SECONDS.toNanos(3);
        while (System.nanoTime() < until && game.h.jumps == 0) Thread.sleep(25);
        if (game.h.jumps != 1) throw new AssertionError("Jump Reset did not jump once");
        Thread.sleep(150);
        if (game.h.jumps != 1) throw new AssertionError("Jump Reset repeated the same damage");
        until = System.nanoTime() + TimeUnit.SECONDS.toNanos(7);
        long reportedJumps = -1;
        while (System.nanoTime() < until) {
            reportedJumps = counter(new String(Files.readAllBytes(status), StandardCharsets.UTF_8),
                    "jump_applied");
            if (reportedJumps >= 1) break;
            Thread.sleep(50);
        }
        if (reportedJumps != 1) throw new AssertionError("Jump Reset status counter was not updated");
        game.gameThread.submit(() -> {
            game.h.C = false;
            game.h.au = 0;
        }).get();
        Thread.sleep(120);
        game.gameThread.submit(() -> game.h.au = 10).get();
        Thread.sleep(120);
        game.gameThread.submit(() -> {
            game.h.C = true;
            game.h.au = 8;
        }).get();
        Thread.sleep(250);
        if (game.h.jumps != 1) throw new AssertionError("Airborne damage caused a late jump");
        game.gameThread.submit(() -> game.h.au = 4).get();
        Thread.sleep(120);
        game.gameThread.submit(() -> game.h.au = 10).get();
        until = System.nanoTime() + TimeUnit.SECONDS.toNanos(3);
        while (System.nanoTime() < until && game.h.jumps < 2) Thread.sleep(25);
        if (game.h.jumps != 2) throw new AssertionError("A second damage pulse was missed");
        checkMovementAndInstantTurn(game, target, session.resolveSibling("config.json"));
        checkRejectedTask(game,status);
        checkDelayedTasks(game, status);
        sessionActive.set(false);
        // Let an in-flight atomic session write finish before the expiry test.
        sessionHeartbeat.join(1000);
        if (heartbeatError.get() != null) throw new AssertionError("Synthetic heartbeat failed", heartbeatError.get());
        if (sessionHeartbeat.isAlive()) throw new AssertionError("Heartbeat did not stop");
        Thread.sleep(950);
        if (game.h.sprinting) throw new AssertionError("Expired session left Sprint active");
        checkStopped(game, 2, "Expired HUD after forced exit");
        writeSession(session, true);
        until = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(650);
        while (System.nanoTime() < until && game.h.y == 0) Thread.sleep(10);
        if (game.h.y == 0) throw new AssertionError("Fresh HUD could not re-enable Aim Assist");
        writeSession(session, false);
        Thread.sleep(150);
        if (game.h.sprinting) throw new AssertionError("Explicit close left Sprint active");
        checkStopped(game, 2, "Explicit close");
        System.out.println("Synthetic game passed (visible Silent, Sprint, No Jump Delay, Jump Reset, Fullbright, startup, forced exit, close)");
    }

    private static void checkCrosshair(ave game, bde target) throws Exception {
        game.gameThread.submit(() -> {
            game.s = new auh();
            game.s.a = auh.Kind.ENTITY;
            game.s.d = target;
            game.h.A = game.h.y = -16f;
            game.h.B = game.h.z = 1f;
            game.h.turns = 0;
        }).get();
        for (int i = 0; i < 8; i++) {
            double noise = i % 2 == 0 ? 0.02 : -0.02;
            game.gameThread.submit(() -> { target.s = 1.0 + noise; target.t = noise; }).get();
            Thread.sleep(25);
        }
        if (game.h.turns != 0 || game.h.y != -16f || game.h.z != 1f) {
            throw new AssertionError("Camera moved while the crosshair was already on a player");
        }
        game.gameThread.submit(() -> {
            game.s = null;
            target.s = 1.0;
            target.t = 0;
            game.h.A = game.h.y = 0f;
            game.h.B = game.h.z = 0f;
        }).get();
        Thread.sleep(250);
        if (game.h.turns < 2 || game.h.y >= 0 || game.h.y < -18.44f) {
            throw new AssertionError("Normal did not resume smoothly after leaving the hitbox");
        }
    }

    private static void checkMovementAndInstantTurn(ave game, bde target, Path config) throws Exception {
        game.gameThread.submit(() -> {
            game.t.ai.h = false;
            game.h.au = 0;
            game.h.b.b = 1f;
            game.h.bn = 5;
            game.t.ac.h = false;
        }).get();
        Files.write(config, ("{\"aim_modo\":\"silent\",\"aim_silent_fov\":75,"
                + "\"aim_silent_alcance\":50}").getBytes(StandardCharsets.UTF_8));
        Thread.sleep(300);
        if (!game.h.sprinting || game.h.bn != 5) throw new AssertionError("Movement toggles crossed");
        game.gameThread.submit(() -> {
            game.t.ac.h = true;
            game.h.C = false;
            game.h.b.d = true;
        }).get();
        Thread.sleep(180);
        if (game.h.sprinting || game.h.bn != 5) throw new AssertionError("Crouch or airborne gating failed");
        game.gameThread.submit(() -> {
            game.h.b.d = false;
            game.h.C = true;
            game.h.food.level = 6;
        }).get();
        Thread.sleep(180);
        if (game.h.sprinting || game.h.bn != 0 || game.h.jumps != 2) {
            throw new AssertionError("Hunger check or cooldown reset failed");
        }
        game.gameThread.submit(() -> {
            game.h.food.level = 20;
            game.h.au = 10;
        }).get();
        Thread.sleep(180);
        if (game.h.jumps != 2 || game.h.sprinting) {
            throw new AssertionError("Held jump caused a second impulse or forced a sprint");
        }
        game.gameThread.submit(() -> {
            game.h.au = 0;
            game.t.ac.h = false;
            game.h.A = game.h.y = 360f;
            game.h.B = game.h.z = 0;
            target.s = 3.0;
            target.u = 1.5;
            game.h.turns = 0;
            game.t.ai.h = true;
        }).get();
        Thread.sleep(200);
        double expected = 360.0 - Math.toDegrees(Math.atan2(3, 1.5));
        if (!game.h.sprinting || Math.abs(game.h.y - expected) > 0.001
                || Math.abs(game.h.A - game.h.y) > 0.001 || game.h.turns != 1) {
            throw new AssertionError("Silent did not turn visibly in one update: " + game.h.y
                    + " turns=" + game.h.turns);
        }
        game.gameThread.submit(() -> { game.m = new Object(); game.h.bn = 7; game.t.ac.h = true; }).get();
        Thread.sleep(180);
        if (game.h.sprinting || game.h.bn != 7) throw new AssertionError("Menu did not suspend movement");
        if (game.t.aJ != 0.6f) throw new AssertionError("Menu did not restore normal brightness");
        String paused = new String(Files.readAllBytes(config.resolveSibling("bridge.status")), StandardCharsets.UTF_8);
        if (!paused.contains("state=paused\n")) throw new AssertionError("HUD was not told to pause input");
        game.gameThread.submit(() -> game.m = null).get();
        Thread.sleep(180);
        if (game.h.sprinting || game.h.bn != 0) throw new AssertionError("Sprint started with jump held");
        game.gameThread.submit(() -> game.t.ac.h = false).get();
        Thread.sleep(180);
        if (!game.h.sprinting || game.h.bn != 0) throw new AssertionError("Movement did not resume");
        if (game.t.aJ != 10f) throw new AssertionError("Fullbright did not resume");
        String resumed = new String(Files.readAllBytes(config.resolveSibling("bridge.status")), StandardCharsets.UTF_8);
        if (!resumed.contains("state=ready\n")) throw new AssertionError("HUD was not told to resume input");
    }

    private static void checkRejectedTask(ave game, Path status) throws Exception {
        game.rejectTasks = true;
        long deadline=System.nanoTime()+TimeUnit.SECONDS.toNanos(3);
        while (!new String(Files.readAllBytes(status),StandardCharsets.UTF_8)
                .contains("state=error_mapping_or_schedule\n")) {
            if (System.nanoTime()>deadline) throw new AssertionError("Queue failure was not reported");
            Thread.sleep(10);
        }
        game.observeRelease = true;
        game.rejectTasks = false;
        deadline=System.nanoTime()+TimeUnit.SECONDS.toNanos(3);
        while (game.observeRelease && System.nanoTime()<deadline) Thread.sleep(10);
        if (game.observeRelease || !game.released) throw new AssertionError("First task did not release controls");
        awaitStatus(status,"ready",0);
        System.out.println("Rejected queue task recovered after a game-thread release");
    }

    private static void checkDelayedTasks(ave game, Path status) throws Exception {
        // Keep the synthetic HUD lease alive, but make every queued command stale.
        bdb world = game.f;
        game.gameThread.submit(() -> {
            game.taskDelayMs = 175;
            game.h.A = game.h.y = 0;
            game.h.turns = 0;
            game.h.au = 10;
            game.h.bn = 9;
        }).get();
        String paused = awaitStatus(status, "paused", 0);
        if ((counter(paused, "modules") & 65) != 65 || counter(paused, "movement") != 3
                || counter(paused, "world_ticks") <= 0) {
            throw new AssertionError("Paused heartbeat lost mapped capabilities");
        }
        String refreshed = awaitStatus(status, "paused", counter(paused, "updated_ms"));
        for (String name : new String[]{"world_ticks", "aim_applied", "jump_applied"}) {
            if (counter(refreshed, name) != counter(paused, name)) {
                throw new AssertionError("Delayed tasks advanced " + name);
            }
        }
        game.gameThread.submit(() -> {
            if (game.h.sprinting || game.t.aJ != 0.6f || game.h.turns != 0 || game.h.jumps != 2
                    || game.h.bn != 9) throw new AssertionError("Stale task applied or retained controls");
            game.taskDelayMs = 0;
        }).get();
        String fresh = awaitStatus(status, "ready", counter(refreshed, "updated_ms"));
        if (counter(fresh, "world_ticks") <= counter(paused, "world_ticks") || game.h.jumps != 2) {
            throw new AssertionError("Fresh task did not resume safely");
        }
        game.gameThread.submit(() -> {
            game.taskDelayMs = 175;
            game.f = null;
            game.h.au = 0;
        }).get();
        String waiting = awaitStatus(status, "waiting_world", counter(fresh, "updated_ms"));
        String next = awaitStatus(status, "waiting_world", counter(waiting, "updated_ms"));
        if (counter(next, "world_ticks") != counter(waiting, "world_ticks")) {
            throw new AssertionError("Waiting heartbeat fabricated a tick");
        }
        game.gameThread.submit(() -> {
            game.f = world;
            game.taskDelayMs = 0;
        }).get();
        awaitStatus(status, "ready", counter(next, "updated_ms"));
        System.out.println("Delayed game-thread tasks released controls, refreshed status and resumed safely");
    }

    private static String awaitStatus(Path path, String expected, long after) throws Exception {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(3);
        while (System.nanoTime() < deadline) {
            String text = new String(Files.readAllBytes(path), StandardCharsets.UTF_8);
            if (text.contains("state=" + expected + "\n") && counter(text, "updated_ms") > after) return text;
            if (text.contains("state=error_")) throw new AssertionError("Bridge failed during delay test");
            Thread.sleep(25);
        }
        throw new AssertionError("Missing " + expected + " heartbeat after " + after);
    }

    private static void checkStopped(ave game, int expectedJumps, String scenario) throws Exception {
        game.gameThread.submit(() -> {
            game.h.A = game.h.y = 0.0f;
            game.h.au = 0;
        }).get();
        Thread.sleep(100);
        game.gameThread.submit(() -> game.h.au = 10).get();
        Thread.sleep(250);
        if (game.t.aJ != 0.6f) throw new AssertionError("Brightness was not restored at " + scenario);
        if (game.h.y != 0.0f || game.h.jumps != expectedJumps) {
            throw new AssertionError(scenario + " allowed aiming or jumping");
        }
        game.gameThread.submit(() -> game.h.au = 0).get();
        Thread.sleep(100);
    }

    private static void writeSession(Path session, boolean active) throws Exception {
        Path temp = session.resolveSibling("session.status.tmp");
        String pid = ManagementFactory.getRuntimeMXBean().getName().split("@")[0];
        Files.write(temp, ("active=" + (active ? 1 : 0)
                + "\npid=42\ngame_pid=" + pid + "\naim=1\njump=1\nsprint=1\nno_jump_delay=1\nmodules=65\nupdated_ms="
                + System.currentTimeMillis() + "\n")
                .getBytes(StandardCharsets.UTF_8));
        for (int retry = 0; ; retry++) {
            try {
                Files.move(temp, session, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
                return;
            } catch (java.nio.file.AccessDeniedException sharing) {
                if (retry == 4) throw sharing;
                Thread.sleep(1L << retry);
            }
        }
    }

    private static long counter(String status, String name) {
        for (String line : status.split("\\n")) {
            if (line.startsWith(name + "=")) return Long.parseLong(line.substring(name.length() + 1).trim());
        }
        return -1;
    }
}

final class ave {
    private static final ave INSTANCE = new ave();
    final ExecutorService gameThread = Executors.newSingleThreadExecutor(task -> {
        Thread thread = new Thread(task, "Fake game thread");
        thread.setDaemon(true);
        return thread;
    });
    public bdb f;
    public bew h;
    public avh t = new avh();
    public Object m;
    public boolean r;
    public auh s;
    int taskDelayMs;
    volatile boolean rejectTasks, observeRelease, released;

    public static ave A() { return INSTANCE; }
    public Future<?> a(Runnable task) {
        if (rejectTasks) throw new java.util.concurrent.RejectedExecutionException("synthetic queue interruption");
        return gameThread.submit(() -> {
            if (taskDelayMs > 0) Thread.sleep(taskDelayMs);
            task.run();
            if (observeRelease) {
                released=!h.sprinting && t.aJ==0.6f;
                observeRelease=false;
            }
            return null;
        });
    }
}

abstract class pk {
    private final int id;
    public double s, t, u;
    public volatile float y, z, A, B, K;
    public volatile int turns;
    public boolean C, D;
    public volatile boolean sprinting;
    public boolean aw() { return sprinting; }
    public void d(boolean value) { sprinting = value; }
    public pk m;
    public boolean invisible, water, lava;

    pk(int id) { this.id = id; }
    public int F() { return id; }
    public boolean f(wn viewer) { return invisible; }
    public boolean V() { return water; }
    public boolean ab() { return lava; }
    public void c(float yawInput, float pitchInput) {
        float oldYaw = y;
        float oldPitch = z;
        y = (float) (y + yawInput * 0.15d);
        z = (float) (z - pitchInput * 0.15d);
        z = Math.max(-90.0f, Math.min(90.0f, z));
        A += y - oldYaw;
        B += z - oldPitch;
        turns++;
    }
}

abstract class pr extends pk {
    public int au;
    public volatile int bn;
    public boolean blind, nausea;
    public boolean a(pe potion) { return potion == pe.q ? blind : nausea; }
    public boolean alive = true;
    pr(int id) { super(id); }
    public boolean ai() { return alive; }
    public boolean t(pk target) { return true; }
}

abstract class wn extends pr {
    public xg food = new xg();
    public xg cl() { return food; }
    public wl bA = new wl();
    public boolean spectator, using;
    public volatile int jumps;
    public Object team;
    wn(int id) { super(id); }
    public float aS() { return 1.62f; }
    public boolean v() { return spectator; }
    public boolean bS() { return using; }
    public Object bO() { return team; }
    public void bF() { jumps++; }
}

final class bew extends wn {
    public float bH, bI;
    public boolean ak;
    public beu b = new beu();
    public boolean av() { return b.d; }
    bew(int id) { super(id); }
}
final class beu { public float b; public boolean d; }
final class pe { public static final pe q = new pe(), k = new pe(); }
final class xg { public int level = 20; public int a() { return level; } }
final class bde extends wn { bde(int id) { super(id); } }
class adm { public final List<wn> j = new ArrayList<wn>(); }
final class bdb extends adm {}
final class wl { public boolean b, c; }
final class avh { public float aJ = 0.6f; public avb ai = new avb(), ac = new avb(), ad = new avb(), ae = new avb(); }
final class avb { public boolean h; public boolean d() { return h; } }
final class auh { public Kind a; public pk d; enum Kind { MISS, BLOCK, ENTITY } }
