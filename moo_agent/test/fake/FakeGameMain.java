import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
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
        writeSession(session, true);
        Thread sessionHeartbeat = new Thread(() -> {
            while (sessionActive.get()) {
                try {
                    writeSession(session, true);
                    Thread.sleep(400);
                } catch (InterruptedException stopped) {
                    Thread.currentThread().interrupt();
                    break;
                } catch (Exception error) {
                    throw new IllegalStateException("Synthetic MooClient session failed", error);
                }
            }
        }, "Synthetic MooClient session");
        sessionHeartbeat.setDaemon(true);
        sessionHeartbeat.start();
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
        while (System.nanoTime() < until && game.h.y == 0.0f) {
            if (Files.isRegularFile(status)
                    && new String(Files.readAllBytes(status), StandardCharsets.UTF_8)
                    .contains("state=error_")) {
                throw new AssertionError("The bridge reported a mapping/tick error");
            }
            Thread.sleep(25);
        }
        if (!(game.h.y < 0.0f)) throw new AssertionError("Aim Assist did not turn the camera");
        if (game.h.turns < 1) throw new AssertionError("Aim Assist bypassed vanilla setAngles");
        if (Math.abs(game.h.A - game.h.y) > 0.0001f
                || Math.abs(game.h.B - game.h.z) > 0.0001f) {
            throw new AssertionError("Aim Assist left previous camera angles out of sync");
        }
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

        game.h.au = 10;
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
        sessionActive.set(false);
        sessionHeartbeat.interrupt();
        sessionHeartbeat.join(1000);
        writeSession(session, false);
        Thread.sleep(250);
        game.gameThread.submit(() -> {
            game.h.y = 0.0f;
            game.h.au = 0;
        }).get();
        Thread.sleep(100);
        game.gameThread.submit(() -> game.h.au = 10).get();
        Thread.sleep(250);
        if (game.h.y != 0.0f || game.h.jumps != 2) {
            throw new AssertionError("Closed MooClient session continued to aim or jump");
        }
        System.out.println("Synthetic game Aim Assist and Jump Reset passed");
    }

    private static void writeSession(Path session, boolean active) throws Exception {
        Files.write(session, ("active=" + (active ? 1 : 0)
                + "\npid=42\nupdated_ms=" + System.currentTimeMillis() + "\n")
                .getBytes(StandardCharsets.UTF_8));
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

    public static ave A() { return INSTANCE; }
    public Future<?> a(Runnable task) { return gameThread.submit(task); }
}

abstract class pk {
    private final int id;
    public double s, t, u;
    public float y, z, A, B, K;
    public int turns;
    public boolean C;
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
    public boolean alive = true;
    pr(int id) { super(id); }
    public boolean ai() { return alive; }
    public boolean t(pk target) { return true; }
}

abstract class wn extends pr {
    public wl bA = new wl();
    public boolean spectator, using;
    public int jumps;
    public Object team;
    wn(int id) { super(id); }
    public float aS() { return 1.62f; }
    public boolean v() { return spectator; }
    public boolean bS() { return using; }
    public Object bO() { return team; }
    public void bF() { jumps++; }
}

final class bew extends wn { bew(int id) { super(id); } }
final class bde extends wn { bde(int id) { super(id); } }
class adm { public final List<wn> j = new ArrayList<wn>(); }
final class bdb extends adm {}
final class wl { public boolean b; }
final class avh { public avb ai = new avb(); }
final class avb { public boolean h; public boolean d() { return h; } }
final class auh { public Kind a; enum Kind { MISS, BLOCK, ENTITY } }
