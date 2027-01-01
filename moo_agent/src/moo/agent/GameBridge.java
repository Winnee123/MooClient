package moo.agent;

import java.io.IOException;
import java.lang.instrument.Instrumentation;
import java.lang.management.ManagementFactory;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import moo.MooNative;

/**
 * Minecraft 1.8.9 adapter loaded at JVM startup. All game objects are read and
 * changed on the game's task thread; the scheduler only queues that task.
 */
public final class GameBridge {
    private static final AtomicBoolean STARTED = new AtomicBoolean();
    private static final long START_NANOS = System.nanoTime();
    private static final long MAX_TASK_AGE_MS = 100;
    private static final double[] EMPTY_PLAYER = new double[6];
    private static final long[] EMPTY_IDS = new long[0];
    private static final double[] EMPTY_TARGETS = new double[0];
    private static final byte[] EMPTY_FLAGS = new byte[0];

    private final Instrumentation instrumentation;
    private final ScheduledExecutorService scheduler;
    private final AgentSettings.Watcher settings = AgentSettings.Watcher.local();
    private final AtomicBoolean queued = new AtomicBoolean();
    private final double[] output = new double[2];
    private final Path statusPath;
    private final long processId;
    private final long context;
    private volatile Bindings bindings;
    private volatile long mappedAtNanos;
    private volatile boolean active = true;
    private volatile boolean tracking;
    private volatile boolean rendering;
    private volatile boolean cleanupPending;
    private long nextFrameMs;
    private long nextIdlePollMs, nextSettingsMs;
    private long nextWorldMs;
    private AgentSettings snapshot = AgentSettings.disabled();
    private AgentSettings configuredAim;
    private ModuleOptions configuredModules;
    private String publishedState;
    private long lastPublishMs;
    private int publishedModules;
    private long worldTicks;
    private long aimApplied;
    private long jumpApplied;

    private GameBridge(Instrumentation instrumentation, long context) {
        this.instrumentation = instrumentation;
        this.context = context;
        String local = System.getenv("LOCALAPPDATA");
        Path root = local == null || local.isEmpty()
                ? Paths.get(System.getProperty("java.io.tmpdir")) : Paths.get(local);
        statusPath = root.resolve("MooClient").resolve("bridge.status");
        processId = currentProcessId();
        scheduler = Executors.newSingleThreadScheduledExecutor(new ThreadFactory() {
            @Override
            public Thread newThread(Runnable task) {
                Thread thread = new Thread(task, "MooClient bridge");
                thread.setDaemon(true);
                return thread;
            }
        });
    }

    public static void start(Instrumentation instrumentation) {
        if (instrumentation == null || !STARTED.compareAndSet(false, true)) return;
        long context = MooNative.create();
        if (context == 0) throw new IllegalStateException("Native MooClient context unavailable");
        final GameBridge bridge = new GameBridge(instrumentation, context);
        bridge.publish("waiting_game");
        Runtime.getRuntime().addShutdownHook(new Thread(new Runnable() {
            @Override
            public void run() {
                bridge.close();
            }
        }, "MooClient shutdown"));
        bridge.scheduler.scheduleWithFixedDelay(new Runnable() {
            @Override
            public void run() {
                bridge.poll();
            }
        }, 0, 8, TimeUnit.MILLISECONDS);
    }

    private static long elapsedMs() {
        return (System.nanoTime() - START_NANOS) / 1_000_000L;
    }

    private void poll() {
        if (!active) return;
        long now = elapsedMs();
        if (!tracking && now < nextIdlePollMs) return;
        nextIdlePollMs = now + (rendering ? 16 : 45);
        try {
            Bindings current = bindings;
            if (current == null) {
                for (Class<?> candidate : instrumentation.getAllLoadedClasses()) {
                    String name = candidate.getName();
                    if (!"ave".equals(name) && !"net.minecraft.client.Minecraft".equals(name)) {
                        continue;
                    }
                    current = Bindings.resolve(candidate);
                    bindings = current;
                    mappedAtNanos = System.nanoTime();
                    publish("mapped");
                    break;
                }
            }
            // Allow normal client startup to initialize Minecraft before the
            // first reflective singleton call from our scheduler thread.
            if (current == null) {
                publish("waiting_game");
                return;
            }
            if (System.nanoTime() - mappedAtNanos < 1_000_000_000L
                    || !queued.compareAndSet(false, true)) return;
            // Disk access stays on the scheduler. Never queue a backlog of
            // rotations while a slow frame is blocking the game thread.
            if (!cleanupPending && now >= nextSettingsMs) {
                snapshot = settings.refresh(now, processId);
                nextSettingsMs = now + 45;
            }
            final AgentSettings config = snapshot;
            final Bindings game = current;
            Object minecraft = game.singleton.invoke(null);
            if (minecraft == null) {
                queued.set(false);
                publish("mapped");
                return;
            }
            game.enqueue.invoke(minecraft, new Runnable() {
                @Override
                public void run() {
                    try {
                        tick(game, config, now);
                    } finally {
                        queued.set(false);
                    }
                }
            });
        } catch (Throwable failure) {
            queued.set(false);
            if (bindings == null || failure instanceof Error) {
                fail("mapping_or_schedule", failure);
                return;
            }
            // Do not destroy the context while the game still owns temporary inputs.
            // The next accepted task can only release them. Never replay this snapshot.
            tracking = rendering = false;
            cleanupPending = true;
            nextIdlePollMs = now + 200;
            nextSettingsMs = 0;
            publish("error_mapping_or_schedule");
        }
    }

    private synchronized void tick(Bindings game, AgentSettings config, long scheduledMs) {
        if (!active) return;
        try {
            long nowMs = elapsedMs();
            if (cleanupPending || nowMs - scheduledMs > MAX_TASK_AGE_MS) {
                pauseDelayedTask(game, nowMs);
                cleanupPending = false;
                return;
            }
            boolean worldStep = (!tracking && !rendering) || nowMs >= nextWorldMs;
            if (!config.sameAimConfiguration(configuredAim)) {
                int[] aim = config.aim;
                int result = MooNative.configure(context, config.aimMode, aim[0], aim[1],
                        aim[2], aim[3], aim[4], aim[5]);
                if (result < 0) throw new IllegalStateException("Invalid Aim Assist configuration");
                configuredAim = config;
            }

            Object minecraft = game.singleton.invoke(null);
            Object player = minecraft == null ? null : game.player.get(minecraft);
            Object world = minecraft == null ? null : game.world.get(minecraft);
            if (player == null || world == null) {
                tracking = rendering = false;
                game.movement.release();
                game.locals.release(context);
                cancelPending(nowMs, 0, config.jumpDelayMs, config.jumpMaxWaitMs);
                publish("waiting_world");
                return;
            }
            boolean focused = game.focused.getBoolean(minecraft);
            Object screen = game.currentScreen.get(minecraft);
            boolean menuOpen = screen != null;
            boolean alive = callBoolean(game.isAlive, player)
                    && !callBoolean(game.isSpectator, player);
            Object options = game.gameSettings.get(minecraft);
            boolean canMove = alive && focused && !menuOpen;
            rendering = canMove && game.locals.hasScene(config.modules);
            if (!worldStep && canMove) {
                if (rendering && nowMs >= nextFrameMs) {
                    game.locals.renderHud(context, nowMs, minecraft, world, player,
                            config.modules, config.trajectoriesGhost);
                    nextFrameMs = nowMs + 16;
                }
                if (!tracking) return;
            }
            Object key = game.attackKey.get(options);
            boolean attacking = callBoolean(game.isKeyDown, key);
            boolean usingItem = callBoolean(game.isUsingItem, player);
            boolean mining = attacking && game.isMiningBlock(minecraft);
            Object pointed = game.pointedPlayer(minecraft);
            if (worldStep || !canMove) {
                worldTicks++;
                nextWorldMs = nowMs + 45;
                nextFrameMs = nowMs + 16;
                if (configuredModules != config.modulesConfig) {
                    game.movement.configure(config.modulesConfig);
                    game.locals.configure(config.modulesConfig);
                    configuredModules = config.modulesConfig;
                }
                game.locals.configureTiming(config);
                game.locals.tick(context, nowMs, minecraft, world, player, options, screen, pointed,
                        alive ? config.modules : 0, canMove, attacking, mining, usingItem,
                        config.fullbrightBrightness, config.antiDebuffReduction, config.fullbrightFadeMs,
                        config.trajectoriesGhost);
                game.movement.tick(player, options, canMove && config.sprintEnabled,
                        canMove && config.noJumpDelayEnabled);
            }
            boolean aim = config.aimEnabled && alive && game.locals.rules.weaponAllowed(player);
            tracking = aim && canMove && attacking && !usingItem && !mining;
            int aimFlags = bits(aim, focused, menuOpen,
                    attacking, usingItem, mining);
            double[] playerValues = new double[]{
                    game.x.getDouble(player), game.y.getDouble(player), game.z.getDouble(player),
                    ((Number) game.eyeHeight.invoke(player)).doubleValue(),
                    game.yaw.getFloat(player), game.pitch.getFloat(player)};
            // Once Minecraft itself reports a player under the crosshair, do
            // not drag the camera back to an imaginary point on their torso.
            Targets targets = tracking && pointed == null
                    ? game.targets(world, player, playerValues, config.aim[1] / 10.0) : Targets.EMPTY;
            int aimResult = MooNative.aimTick(context, nowMs, aimFlags, playerValues,
                    targets.ids, targets.positions, targets.flags, output);
            if (aimResult < 0) throw new IllegalStateException("Native Aim Assist tick failed");
            if (aimResult == 1 || aimResult == 2) {
                float beforeYaw = game.yaw.getFloat(player);
                float beforePitch = game.pitch.getFloat(player);
                double deltaYaw = output[0], deltaPitch = output[1];
                if (aimResult == 2) {
                    // The HUD retains the name Silent. The requested turn is visible
                    // and reaches the absolute target in one ordinary camera update.
                    deltaYaw = shortestTurn(output[0] - beforeYaw);
                    deltaPitch = output[1] - beforePitch;
                }
                double limit = aimResult == 2 ? config.aim[0] + 0.001 : 45.0;
                if (!Double.isFinite(deltaYaw) || !Double.isFinite(deltaPitch)
                        || Math.abs(deltaYaw) > limit || Math.abs(deltaPitch) > limit
                        || (aimResult == 2 && config.aimMode != 1)) {
                    throw new IllegalStateException("Native Aim Assist output out of range");
                }
                // Vanilla's mouse path updates current and previous rotations
                // together. Writing only rotationYaw/Pitch makes the renderer
                // interpolate between inconsistent values until the next tick.
                if (Math.abs(deltaYaw) > 0.0001 || Math.abs(deltaPitch) > 0.0001) {
                    game.turn.invoke(player, (float) (deltaYaw / 0.15),
                            (float) (-deltaPitch / 0.15));
                }
                if (Math.abs(game.yaw.getFloat(player) - beforeYaw) > 0.0001
                        || Math.abs(game.pitch.getFloat(player) - beforePitch) > 0.0001) {
                    aimApplied++;
                }
            }

            if (!worldStep && canMove) return;
            Object capabilities = game.capabilities.get(player);
            boolean flying = capabilities != null && game.isFlying.getBoolean(capabilities);
            // A held jump key already belongs to vanilla. Sampling the
            // damage with Jump Reset disabled also prevents a delayed retry.
            boolean allowJump = config.jumpEnabled && !game.movement.jumping(options);
            int jumpFlags = bits(allowJump, game.onGround.getBoolean(player), alive,
                    focused, menuOpen, callBoolean(game.inWater, player),
                    callBoolean(game.inLava, player), game.riding.get(player) != null, flying);
            int jumpResult = MooNative.jumpTick(context, nowMs, jumpFlags,
                    game.hurtTime.getInt(player), config.jumpDelayMs, config.jumpMaxWaitMs,
                    config.jumpChance, config.jumpAccuracyMin, config.jumpAccuracyMax);
            if (jumpResult < 0) throw new IllegalStateException("Native Jump Reset tick failed");
            if (jumpResult == 1) {
                game.jump.invoke(player);
                jumpApplied++;
            }
            // Publish immediately on screen/focus transitions so the local HUD
            // can suspend mouse input while a chat, container or menu is open.
            publish(canMove ? "ready" : "paused");
        } catch (Throwable failure) {
            game.movement.release();
            game.locals.release(context);
            fail("tick", failure);
        }
    }

    static double shortestTurn(double degrees) {
        double wrapped = degrees % 360.0;
        if (wrapped >= 180.0) return wrapped - 360.0;
        if (wrapped < -180.0) return wrapped + 360.0;
        return wrapped;
    }

    /** Delayed game-thread work may revoke controls and report state, never replay a command. */
    private void pauseDelayedTask(Bindings game, long nowMs) throws ReflectiveOperationException {
        tracking = rendering = false;
        game.movement.release();
        Object minecraft = game.singleton.invoke(null);
        Object player = minecraft == null ? null : game.player.get(minecraft);
        Object world = player == null ? null : game.world.get(minecraft);
        game.locals.pause(context, minecraft, world);
        boolean inWorld = world != null;
        // Observe a hit with input disabled so the next fresh task cannot replay it.
        int hurt = inWorld ? game.hurtTime.getInt(player) : 0;
        cancelPending(nowMs, hurt, 0, 0);
        publish(inWorld ? "paused" : "waiting_world");
    }

    private void cancelPending(long nowMs, int hurt, int delayMs, int maxWaitMs) {
        int aim = MooNative.aimTick(context, nowMs, 0, EMPTY_PLAYER,
                EMPTY_IDS, EMPTY_TARGETS, EMPTY_FLAGS, output);
        int jump = MooNative.jumpTick(context, nowMs, 0, hurt, delayMs, maxWaitMs, 0, 0, 0);
        if (aim < 0 || jump < 0) throw new IllegalStateException("Native reset failed");
    }

    private static int bits(boolean... values) {
        int result = 0;
        for (int i = 0; i < values.length; i++) if (values[i]) result |= 1 << i;
        return result;
    }

    private static boolean callBoolean(Method method, Object owner, Object... arguments)
            throws ReflectiveOperationException {
        return (Boolean) method.invoke(owner, arguments);
    }

    private static long currentProcessId() {
        String runtimeName = ManagementFactory.getRuntimeMXBean().getName();
        int separator = runtimeName.indexOf('@');
        if (separator <= 0) return 0;
        try {
            long value = Long.parseLong(runtimeName.substring(0, separator));
            return value > 0 && value <= 0xffff_ffffL ? value : 0;
        } catch (NumberFormatException invalid) {
            return 0;
        }
    }

    private synchronized void fail(String stage, Throwable failure) {
        if (!active) return;
        active = false;
        scheduler.shutdownNow();
        if (bindings != null) bindings.locals.restoreVisuals();
        publish("error_" + stage);
        System.err.println("[MooClient] bridge " + stage + ": "
                + failure.getClass().getSimpleName());
        MooNative.destroy(context);
    }

    private synchronized void close() {
        if (!active) return;
        active = false;
        scheduler.shutdownNow();
        if (bindings != null) bindings.locals.restoreVisuals();
        publish("stopped");
        MooNative.destroy(context);
    }

    private synchronized void publish(String state) {
        if (!active && !state.equals("stopped") && !state.startsWith("error_")) return;
        long now = System.currentTimeMillis();
        Bindings game = bindings;
        int modules = game == null ? 0 : game.locals.available();
        long interval = "ready".equals(state) ? 5000 : 1000;
        if (state.equals(publishedState) && publishedModules == modules
                && now >= lastPublishMs && now - lastPublishMs < interval) return;
        try {
            Files.createDirectories(statusPath.getParent());
            Path part = statusPath.resolveSibling("bridge.status.tmp");
            int movement = game == null ? 0 : bits(game.movement.supportsSprint(),
                    game.movement.supportsNoJumpDelay());
            Files.write(part, ("protocol=7\nstate=" + state + "\nmovement=" + movement
                    + "\nmodules=" + Integer.toUnsignedString(modules)
                    + "\npid=" + processId + "\nupdated_ms=" + now
                    + "\nworld_ticks=" + worldTicks
                    + "\naim_applied=" + aimApplied
                    + "\njump_applied=" + jumpApplied + "\n")
                    .getBytes(StandardCharsets.UTF_8));
            try {
                Files.move(part, statusPath, StandardCopyOption.ATOMIC_MOVE,
                        StandardCopyOption.REPLACE_EXISTING);
            } catch (AtomicMoveNotSupportedException unsupported) {
                Files.move(part, statusPath, StandardCopyOption.REPLACE_EXISTING);
            }
            publishedState = state;
            publishedModules = modules;
            lastPublishMs = now;
        } catch (IOException ignored) {
            // Keep the previous state so the next tick retries publication.
        }
    }

    /** Resolved members of this exact game classloader; no MCP classes on our classpath. */
    private static final class Bindings {
        final Method singleton, enqueue, eyeHeight, isAlive, isSpectator, isUsingItem, turn;
        final Method isKeyDown, lineOfSight, isInvisible, getTeam;
        final Method entityId, inWater, inLava, jump;
        final Field world, player, gameSettings, currentScreen, focused, objectMouseOver;
        final Field hitType, hitEntity, attackKey, players, x, y, z, yaw, pitch, height;
        final Field onGround, hurtTime, capabilities, isFlying, riding;
        final Class<?> entityClass, playerClass;
        final Movement movement;
        final LocalModules locals;

        private Bindings(Class<?> minecraft) throws ReflectiveOperationException {
            singleton = method(minecraft, new Class<?>[0], "A", "getMinecraft");
            enqueue = method(minecraft, new Class<?>[]{Runnable.class}, "a", "addScheduledTask");
            world = field(minecraft, "f", "theWorld");
            player = field(minecraft, "h", "thePlayer");
            gameSettings = field(minecraft, "t", "gameSettings");
            currentScreen = field(minecraft, "m", "currentScreen");
            focused = field(minecraft, "r", "inGameHasFocus");
            objectMouseOver = field(minecraft, "s", "objectMouseOver");
            hitType = field(objectMouseOver.getType(), "a", "typeOfHit");
            attackKey = field(gameSettings.getType(), "ai", "keyBindAttack");
            isKeyDown = method(attackKey.getType(), new Class<?>[0], "d", "isKeyDown");
            players = field(world.getType(), "j", "playerEntities");
            playerClass = player.getType();
            movement = new Movement(playerClass, gameSettings.getType());
            locals = new LocalModules(minecraft, playerClass, gameSettings.getType());
            x = field(playerClass, "s", "posX");
            y = field(playerClass, "t", "posY");
            z = field(playerClass, "u", "posZ");
            yaw = field(playerClass, "y", "rotationYaw");
            pitch = field(playerClass, "z", "rotationPitch");
            height = field(playerClass, "K", "height");
            onGround = field(playerClass, "C", "onGround");
            hurtTime = field(playerClass, "au", "hurtTime");
            capabilities = field(playerClass, "bA", "capabilities");
            isFlying = field(capabilities.getType(), "b", "isFlying");
            riding = field(playerClass, "m", "ridingEntity");
            entityClass = x.getDeclaringClass();
            Field entity = null;
            try {
                Field hit = field(objectMouseOver.getType(), "d", "entityHit");
                if (entityClass.isAssignableFrom(hit.getType())) entity = hit;
            } catch (NoSuchFieldException | SecurityException unavailable) {
                // Position-based stabilization still works without this hint.
            }
            hitEntity = entity;
            entityId = method(playerClass, new Class<?>[0], "F", "getEntityId");
            eyeHeight = method(playerClass, new Class<?>[0], "aS", "getEyeHeight");
            turn = method(playerClass, new Class<?>[]{float.class, float.class}, "c", "setAngles");
            isAlive = method(playerClass, new Class<?>[0], "ai", "isEntityAlive");
            isSpectator = method(playerClass, new Class<?>[0], "v", "isSpectator");
            isUsingItem = method(playerClass, new Class<?>[0], "bS", "isUsingItem");
            getTeam = method(playerClass, new Class<?>[0], "bO", "getTeam");
            isInvisible = method(playerClass,
                    new Class<?>[]{getTeam.getDeclaringClass()},
                    "f", "isInvisibleToPlayer");
            lineOfSight = method(playerClass, new Class<?>[]{entityClass}, "t", "canEntityBeSeen");
            inWater = method(playerClass, new Class<?>[0], "V", "isInWater");
            inLava = method(playerClass, new Class<?>[0], "ab", "isInLava");
            jump = method(playerClass, new Class<?>[0], "bF", "jump");
            if (singleton.getReturnType() != minecraft || !List.class.isAssignableFrom(players.getType())
                    || x.getType() != double.class || y.getType() != double.class
                    || z.getType() != double.class || yaw.getType() != float.class
                    || pitch.getType() != float.class || height.getType() != float.class
                    || onGround.getType() != boolean.class || hurtTime.getType() != int.class
                    || focused.getType() != boolean.class || isFlying.getType() != boolean.class
                    || eyeHeight.getReturnType() != float.class
                    || turn.getReturnType() != void.class
                    || entityId.getReturnType() != int.class
                    || isAlive.getReturnType() != boolean.class
                    || isSpectator.getReturnType() != boolean.class
                    || isUsingItem.getReturnType() != boolean.class
                    || isKeyDown.getReturnType() != boolean.class
                    || isInvisible.getReturnType() != boolean.class
                    || lineOfSight.getReturnType() != boolean.class
                    || inWater.getReturnType() != boolean.class
                    || inLava.getReturnType() != boolean.class
                    || !hitType.getType().isEnum()
                    || !entityClass.isAssignableFrom(riding.getType())) {
                throw new NoSuchFieldException("Minecraft 1.8.9 layout mismatch");
            }
        }

        static Bindings resolve(Class<?> minecraft) throws ReflectiveOperationException {
            return new Bindings(minecraft);
        }

        boolean isMiningBlock(Object minecraft) throws ReflectiveOperationException {
            Object hit = objectMouseOver.get(minecraft);
            if (hit == null) return false;
            Object kind = hitType.get(hit);
            return kind instanceof Enum && "BLOCK".equals(((Enum<?>) kind).name());
        }

        Object pointedPlayer(Object minecraft) throws IllegalAccessException {
            if (hitEntity == null) return null;
            Object hit = objectMouseOver.get(minecraft);
            if (hit == null) return null;
            Object kind = hitType.get(hit);
            if (!(kind instanceof Enum) || !"ENTITY".equals(((Enum<?>) kind).name())) return null;
            Object entity = hitEntity.get(hit);
            return getTeam.getDeclaringClass().isInstance(entity) ? entity : null;
        }

        Targets targets(Object worldObject, Object local, double[] player, double range)
                throws ReflectiveOperationException {
            Object source = players.get(worldObject);
            if (!(source instanceof List)) return Targets.EMPTY;
            List<?> all = (List<?>) source;
            List<Object> selected = new ArrayList<Object>(Math.min(all.size(), 64));
            Object localTeam = getTeam.invoke(local);
            for (Object candidate : all) {
                if (candidate == null || candidate == local || !entityClass.isInstance(candidate)) continue;
                double dx = x.getDouble(candidate) - player[0];
                double dz = z.getDouble(candidate) - player[2];
                if (dx * dx + dz * dz > range * range || !callBoolean(isAlive, candidate)
                        || callBoolean(isSpectator, candidate)
                        || callBoolean(isInvisible, candidate, local)
                        || !locals.rules.eligible(local, candidate)
                        || !callBoolean(lineOfSight, local, candidate)) continue;
                Object team = getTeam.invoke(candidate);
                if (localTeam != null && localTeam.equals(team)) continue;
                selected.add(candidate);
                if (selected.size() == 4096) break;
            }
            int count = selected.size();
            long[] ids = new long[count];
            double[] positions = new double[count * 4];
            byte[] flags = new byte[count];
            for (int i = 0; i < count; i++) {
                Object target = selected.get(i);
                ids[i] = ((Number) entityId.invoke(target)).longValue();
                positions[i * 4] = x.getDouble(target);
                positions[i * 4 + 1] = y.getDouble(target);
                positions[i * 4 + 2] = z.getDouble(target);
                positions[i * 4 + 3] = height.getFloat(target);
                flags[i] = 3;
            }
            return new Targets(ids, positions, flags);
        }

        private static Field field(Class<?> type, String... names) throws NoSuchFieldException {
            for (String name : names) {
                for (Class<?> owner = type; owner != null; owner = owner.getSuperclass()) {
                    try {
                        Field value = owner.getDeclaredField(name);
                        value.setAccessible(true);
                        return value;
                    } catch (NoSuchFieldException absent) {
                        // Try the next owner or name.
                    }
                }
            }
            throw new NoSuchFieldException(type.getName());
        }

        private static Method method(Class<?> type, Class<?>[] arguments, String... names)
                throws NoSuchMethodException {
            for (String name : names) {
                for (Class<?> owner = type; owner != null; owner = owner.getSuperclass()) {
                    try {
                        Method value = owner.getDeclaredMethod(name, arguments);
                        value.setAccessible(true);
                        return value;
                    } catch (NoSuchMethodException absent) {
                        // Try the next owner or name.
                    }
                }
            }
            throw new NoSuchMethodException(type.getName());
        }
    }

    private static final class Targets {
        static final Targets EMPTY = new Targets(EMPTY_IDS, EMPTY_TARGETS, EMPTY_FLAGS);
        final long[] ids;
        final double[] positions;
        final byte[] flags;

        Targets(long[] ids, double[] positions, byte[] flags) {
            this.ids = ids;
            this.positions = positions;
            this.flags = flags;
        }
    }
}
