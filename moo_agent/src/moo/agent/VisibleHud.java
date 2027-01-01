package moo.agent;

import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.util.List;
import java.util.UUID;

/** Read-only first-person HUD samples. Call on the game thread. */
final class VisibleHud {
    static final int NAME_TAGS = 1 << 20, PLAYER_ESP = 1 << 21, ITEM_ESP = 1 << 22;
    static final int INDICATORS = 1 << 23, POINTERS = 1 << 24, TRAJECTORIES = 1 << 25, PING_FIX = 1 << 26;
    static final int BLOCK_ESP = 1 << 27, CHEST_ESP = 1 << 28;
    private static final int PLAYERS = NAME_TAGS | PLAYER_ESP | POINTERS;
    private static final int ENTITIES = PLAYERS | ITEM_ESP | INDICATORS;
    private Ping ping;
    private View view;
    private Entities entities;
    private Trajectory trajectory;
    private Blocks blocks;
    private Chests chests;
    private String status = "ok";

    VisibleHud(Class<?> minecraft, Class<?> player) {
        try {
            ping = new Ping(player);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unsupported) {
            // The local latency cache isn't required for the scene.
        }
        try {
            view = new View(minecraft, player);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unsupported) {
            return;
        }
        try {
            entities = new Entities(minecraft, player, view);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unsupported) {
            // Leave the independent trajectory preview available.
        }
        try {
            trajectory = new Trajectory(player);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unsupported) {
            // No item mappings on this version.
        }
        try {
            blocks = new Blocks(minecraft, view);
            chests = new Chests(minecraft);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unsupported) {
            // Block targeting doesn't depend on the render list.
        }
    }

    int supported() {
        return (ping == null ? 0 : PING_FIX) | (trajectory == null ? 0 : TRAJECTORIES)
                | (blocks == null ? 0 : BLOCK_ESP) | (chests == null ? 0 : CHEST_ESP)
                | (entities == null ? 0 : entities.supported());
    }

    String status() {
        return status;
    }

    String frame(Object minecraft, Object player, int enabled) {
        status = "ok";
        enabled &= supported();
        if (enabled == 0) return "";
        if (minecraft == null || player == null) {
            status = "camera";
            return "";
        }
        Rows rows = new Rows();
        if ((enabled & PING_FIX) != 0) {
            try {
                ping.emit(player, rows);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                status = "ping";
            }
        }
        if ((enabled & ~PING_FIX) == 0) return rows.data.toString();
        Camera camera;
        try {
            if (!view.firstPerson(minecraft, player)) {
                status = "camera";
                return rows.data.toString();
            }
            camera = view.camera(minecraft, player);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            status = "projection";
            return rows.data.toString();
        }
        if (camera == null) {
            status = "projection";
            return rows.data.toString();
        }
        Object target = null;
        if ((enabled & BLOCK_ESP) != 0) {
            try {
                target = blocks.target(view, camera, minecraft, rows);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                status = "blocks";
            }
        }
        if ((enabled & CHEST_ESP) != 0) {
            try {
                chests.emit(blocks, view, camera, minecraft, target, rows);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                status = "blocks";
            }
        }
        if ((enabled & TRAJECTORIES) != 0) {
            try {
                trajectory.emit(view, camera, player, rows);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                status = "path";
            }
        }
        if ((enabled & ENTITIES) != 0 && !entities.emit(view, camera, minecraft, player, enabled, rows)) {
            status = "entities";
        }
        return rows.data.toString();
    }

    private static final class Rows {
        final StringBuilder data = new StringBuilder(256);
        int count;

        void add(String type, double x, double y, double width, double height, String label) {
            add(type, x, y, width, height, label, -1);
        }

        void add(String type, double x, double y, double width, double height, String label, double distance) {
            if (count >= 48) return;
            data.append(type).append(',').append(Math.round(x * 10000)).append(',')
                    .append(Math.round(y * 10000)).append(',').append(Math.round(width * 10000))
                    .append(',').append(Math.round(height * 10000)).append(',').append(label);
            if (distance >= 0) data.append(',').append(Math.round(distance * 10));
            data.append('\n');
            count++;
        }
    }

    /** Reads the server's last tab-list latency for the local player. No probes. */
    private static final class Ping {
        final Field queue;
        final Method uuid, info, latency;

        Ping(Class<?> player) throws ReflectiveOperationException {
            queue = field(player, null, "sendQueue", "a");
            uuid = method(player, "getUniqueID", "aK");
            info = method(queue.getType(), "getPlayerInfo", "a", UUID.class);
            latency = method(info.getReturnType(), "getResponseTime", "c");
            if (latency.getReturnType() != int.class) throw new NoSuchMethodException();
        }

        void emit(Object player, Rows rows) throws ReflectiveOperationException {
            Object cache = queue.get(player);
            if (cache == null) return;
            Object own = info.invoke(cache, uuid.invoke(player));
            if (own == null) return;
            int ms = (Integer) latency.invoke(own);
            if (ms >= 0) rows.add("ping", 0, 0, 0, 0, Integer.toString(ms));
        }
    }

    private static final class View {
        final Field width, height, timer, partial, world, settings, thirdPerson, renderer;
        final Field x, y, z, prevX, prevY, prevZ, yaw, pitch, prevYaw, prevPitch;
        final Method eye, renderEntity, fov, trace;
        final Constructor<?> vector;

        View(Class<?> mc, Class<?> player) throws ReflectiveOperationException {
            width = field(mc, int.class, "displayWidth", "d");
            height = field(mc, int.class, "displayHeight", "e");
            timer = field(mc, null, "timer", "Y");
            partial = field(timer.getType(), float.class, "renderPartialTicks", "c");
            world = field(mc, null, "theWorld", "f");
            settings = field(mc, null, "gameSettings", "t");
            thirdPerson = field(settings.getType(), int.class, "thirdPersonView", "aB");
            renderer = field(mc, null, "entityRenderer", "o");
            fov = method(renderer.getType(), "getFOVModifier", "a", float.class, boolean.class);
            renderEntity = method(mc, "getRenderViewEntity", "ac");
            x = field(player, double.class, "posX", "s");
            y = field(player, double.class, "posY", "t");
            z = field(player, double.class, "posZ", "u");
            prevX = field(player, double.class, "prevPosX", "p");
            prevY = field(player, double.class, "prevPosY", "q");
            prevZ = field(player, double.class, "prevPosZ", "r");
            yaw = field(player, float.class, "rotationYaw", "y");
            pitch = field(player, float.class, "rotationPitch", "z");
            prevYaw = field(player, float.class, "prevRotationYaw", "A");
            prevPitch = field(player, float.class, "prevRotationPitch", "B");
            eye = method(player, "getEyeHeight", "aS");
            trace = blockTrace(world.getType());
            vector = trace.getParameterTypes()[0].getDeclaredConstructor(double.class, double.class, double.class);
            vector.setAccessible(true);
        }

        private static Method blockTrace(Class<?> type) throws NoSuchMethodException {
            for (Method candidate : type.getMethods()) {
                if (!candidate.getName().equals("rayTraceBlocks") && !candidate.getName().equals("a")) continue;
                Class<?>[] args = candidate.getParameterTypes();
                if (args.length != 2 || args[0] != args[1] || candidate.getReturnType().isPrimitive()) continue;
                String name = args[0].getSimpleName();
                if (name.equals("Vec3") || name.equals("aui")) {
                    candidate.setAccessible(true);
                    return candidate;
                }
            }
            throw new NoSuchMethodException("rayTraceBlocks");
        }

        boolean clear(Camera c, Object start, Object end) throws ReflectiveOperationException {
            return trace.invoke(c.world, start, end) == null;
        }

        boolean firstPerson(Object mc, Object player) throws ReflectiveOperationException {
            return renderEntity.invoke(mc) == player && thirdPerson.getInt(settings.get(mc)) == 0;
        }

        Camera camera(Object mc, Object player) throws ReflectiveOperationException {
            Object scene = world.get(mc);
            if (scene == null) return null;
            int w = width.getInt(mc), h = height.getInt(mc);
            float t = partial.getFloat(timer.get(mc));
            if (w < 1 || h < 1 || !(t >= 0 && t <= 1)) return null;
            float degrees = (Float) fov.invoke(renderer.get(mc), t, true);
            if (!(degrees >= 1 && degrees < 179)) return null;
            Camera c = new Camera(scene, t, w / (double) h, degrees,
                    mix(prevX, x, player, t), mix(prevY, y, player, t) + (Float) eye.invoke(player),
                    mix(prevZ, z, player, t), mix(prevYaw, yaw, player, t), mix(prevPitch, pitch, player, t));
            if (!Double.isFinite(c.x + c.y + c.z + c.cy + c.cp)) return null;
            c.origin = vector.newInstance(c.x, c.y, c.z);
            return c;
        }
    }

    // Perspective projection using the renderer's interpolated vertical FOV.
    // View bobbing, damage roll and shader-specific camera transforms aren't modeled.
    private static final class Camera {
        final Object world;
        final double partial, x, y, z, cy, sy, cp, sp, scaleX, scaleY;
        Object origin;
        double screenX, screenY, depth;

        Camera(Object world, double partial, double aspect, float degrees, double x, double y, double z,
               double yaw, double pitch) {
            this.world = world;
            this.partial = partial;
            this.x = x;
            this.y = y;
            this.z = z;
            cy = Math.cos(Math.toRadians(yaw));
            sy = Math.sin(Math.toRadians(yaw));
            cp = Math.cos(Math.toRadians(pitch));
            sp = Math.sin(Math.toRadians(pitch));
            scaleY = 0.5 / Math.tan(Math.toRadians(degrees) / 2);
            scaleX = scaleY / aspect;
        }

        boolean project(double dx, double dy, double dz) {
            double flat = dz * cy - dx * sy;
            depth = flat * cp - dy * sp;
            if (!(depth > 0.05)) return false;
            screenX = 0.5 - (dx * cy + dz * sy) * scaleX / depth;
            screenY = 0.5 - (dy * cp + flat * sp) * scaleY / depth;
            return screenX >= 0 && screenX <= 1 && screenY >= 0 && screenY <= 1;
        }
    }

    private static final class Entities {
        final Class<?> playerClass;
        final Field list, width, height, lastX, lastY, lastZ, vx, vy, vz;
        final Method alive, invisible, hidden, spectator, sneaking, seen, inRange, name;
        Field players;
        Method manager, renderer, showName;

        Entities(Class<?> mc, Class<?> player, View view) throws ReflectiveOperationException {
            Class<?> entity = view.x.getDeclaringClass();
            playerClass = method(player, "getTeam", "bO").getDeclaringClass();
            list = field(view.world.getType(), List.class, "loadedEntityList", "f");
            try {
                players = field(view.world.getType(), List.class, "playerEntities", "j");
            } catch (NoSuchFieldException unavailable) {
                // Wrapped worlds may only expose their general entity list.
            }
            width = field(entity, float.class, "width", "J");
            height = field(entity, float.class, "height", "K");
            lastX = field(entity, double.class, "lastTickPosX", "P");
            lastY = field(entity, double.class, "lastTickPosY", "Q");
            lastZ = field(entity, double.class, "lastTickPosZ", "R");
            vx = field(entity, double.class, "motionX", "v");
            vy = field(entity, double.class, "motionY", "w");
            vz = field(entity, double.class, "motionZ", "x");
            alive = method(entity, "isEntityAlive", "ai");
            invisible = method(entity, "isInvisible", "ax");
            hidden = method(entity, "isInvisibleToPlayer", "f", playerClass);
            spectator = method(playerClass, "isSpectator", "v");
            sneaking = method(entity, "isSneaking", "av");
            seen = method(player, "canEntityBeSeen", "t", entity);
            inRange = method(entity, "isInRangeToRenderDist", "a", double.class);
            name = method(entity, "getName", "e_");
            try {
                manager = method(mc, "getRenderManager", "af");
                renderer = method(manager.getReturnType(), "getEntityRenderObject", "a", entity);
                showName = method(renderer.getReturnType(), "canRenderName", "b", entity);
            } catch (NoSuchMethodException unavailable) {
                // No player names without the game's permission to render them.
            }
        }

        int supported() {
            return showName == null ? ENTITIES & ~NAME_TAGS : ENTITIES;
        }

        boolean emit(View view, Camera c, Object mc, Object local, int flags, Rows rows) {
            Scan scan = new Scan();
            // The general entity list can contain thousands of decorative entries.
            // Prefer the game's player list so a busy lobby cannot crowd out players.
            if ((flags & PLAYERS) != 0 && players != null) {
                try {
                    List<?> people = (List<?>) players.get(c.world);
                    if (people != null && !people.isEmpty()) {
                        collect(people, view, c, mc, local, flags & PLAYERS, rows, scan);
                        flags &= ~PLAYERS;
                    }
                } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                    scan.failed = true;
                }
            }
            if ((flags & ENTITIES) != 0 && rows.count < 48) {
                try {
                    collect((List<?>) list.get(c.world), view, c, mc, local, flags, rows, scan);
                } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                    scan.failed = true;
                }
            }
            return !scan.failed;
        }

        private static final class Scan {
            boolean failed;
            int checks;
        }

        private void collect(List<?> all, View view, Camera c, Object mc, Object local, int flags,
                             Rows rows, Scan scan) {
            for (int i = 0, end = Math.min(1024, all.size()); i < end && rows.count < 48 && scan.checks < 64; i++) {
                try {
                    Object entity = all.get(i);
                    if (entity != null && entity != local) mark(entity, view, c, mc, local, flags, rows, scan);
                } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                    // A stale renderer or unloaded entity must not discard later visible entries.
                    scan.failed = true;
                }
            }
        }

        private void mark(Object entity, View view, Camera c, Object mc, Object local, int flags,
                          Rows rows, Scan scan) throws ReflectiveOperationException {
            boolean player = playerClass.isInstance(entity);
            if (player && (flags & PLAYERS) == 0) return;
            if (!player && (flags & (ITEM_ESP | INDICATORS)) == 0) return;
            String kind = player ? "player" : kind(entity.getClass().getSimpleName());
            if (kind == null) return;
            boolean projectile = kind.equals("projectile");
            if (!player && (flags & (projectile ? INDICATORS : ITEM_ESP)) == 0) return;
            double w = width.getFloat(entity), h = height.getFloat(entity);
            double dx = mix(lastX, view.x, entity, c.partial) - c.x;
            double dy = mix(lastY, view.y, entity, c.partial) + h * 0.5 - c.y;
            double dz = mix(lastZ, view.z, entity, c.partial) - c.z;
            double distanceSq = dx * dx + dy * dy + dz * dz;
            if (!(w > 0 && w <= 8 && h > 0 && h <= 8 && distanceSq <= 64 * 64)
                    || !c.project(dx, dy, dz)) return;
            if (projectile && !incoming(entity, dx, dy, dz, distanceSq)) return;
            if (!(Boolean) alive.invoke(entity) || (Boolean) invisible.invoke(entity)
                    || (Boolean) hidden.invoke(entity, local) || !(Boolean) inRange.invoke(entity, distanceSq)
                    || (player && (Boolean) spectator.invoke(entity))) return;
            scan.checks++;
            if (!(Boolean) seen.invoke(local, entity)) return;
            Object center = view.vector.newInstance(c.x + dx, c.y + dy, c.z + dz);
            if (!view.clear(c, c.origin, center)) return;

            String label = projectile ? "Incoming" : player ? "Player" : "Item";
            if (player && (flags & NAME_TAGS) != 0) {
                label = "";
                try {
                    Object render = renderer.invoke(manager.invoke(mc), entity);
                    if (render != null && !(Boolean) sneaking.invoke(entity) && (Boolean) showName.invoke(render, entity)) {
                        label = clean((String) name.invoke(entity), "Player");
                    }
                } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                    scan.failed = true;
                }
                if (label.isEmpty() && (flags & (PLAYER_ESP | POINTERS)) == 0) return;
            } else if (!projectile && !player) {
                label = clean((String) name.invoke(entity), label);
            }
            // Screen-facing bounds, clipped to the viewport.
            double halfW = w * c.scaleX / (2 * c.depth);
            double halfH = (h * Math.abs(c.cp) + w * Math.abs(c.sp)) * c.scaleY / (2 * c.depth);
            double left = Math.max(0, c.screenX - halfW), right = Math.min(1, c.screenX + halfW);
            double top = Math.max(0, c.screenY - halfH), bottom = Math.min(1, c.screenY + halfH);
            rows.add(kind, (left + right) / 2, (top + bottom) / 2,
                    right - left, bottom - top, label, Math.sqrt(distanceSq));
        }

        private boolean incoming(Object entity, double dx, double dy, double dz, double distanceSq)
                throws IllegalAccessException {
            double x = vx.getDouble(entity), y = vy.getDouble(entity), z = vz.getDouble(entity);
            double speedSq = x * x + y * y + z * z;
            if (!(speedSq > 0.001)) return false;
            double ticks = -(dx * x + dy * y + dz * z) / speedSq;
            return ticks > 0 && ticks <= 20 && distanceSq - ticks * ticks * speedSq <= 9;
        }

        private static String kind(String type) {
            switch (type) {
                case "uz": case "EntityItem": return "item";
                case "wq": case "EntityArrow": case "wx": case "EntitySnowball":
                case "wu": case "EntityLargeFireball": case "ww": case "EntitySmallFireball":
                case "xa": case "EntityEnderPearl": case "xc": case "EntityPotion":
                case "xd": case "EntityWitherSkull": return "projectile";
                default: return null;
            }
        }

        private static String clean(String original, String fallback) {
            if (original == null) return fallback;
            StringBuilder text = new StringBuilder(20);
            for (int i = 0; i < original.length() && text.length() < 20; i++) {
                char ch = original.charAt(i);
                if (ch == '\u00a7') i++;
                else if (ch >= '0' && ch <= '9' || ch >= 'A' && ch <= 'Z'
                        || ch >= 'a' && ch <= 'z' || ch == '_' || ch == '-' || ch == '.') text.append(ch);
            }
            return text.length() == 0 ? fallback : text.toString();
        }
    }

    /** Mark the actual crosshair hit only while the current view still hits that block. */
    private static final class Blocks {
        final Field hover, type, side;
        final Method position, x, y, z, state, block, id, name;

        Blocks(Class<?> mc, View view) throws ReflectiveOperationException {
            hover = field(mc, null, "objectMouseOver", "s");
            Class<?> hit = hover.getType();
            type = field(hit, Enum.class, "typeOfHit", "a");
            side = field(hit, null, "sideHit", "b");
            position = method(hit, "getBlockPos", "a");
            Class<?> pos = position.getReturnType();
            x = method(pos, "getX", "n");
            y = method(pos, "getY", "o");
            z = method(pos, "getZ", "p");
            state = method(view.world.getType(), "getBlockState", "p", pos);
            block = method(state.getReturnType(), "getBlock", "c");
            id = method(block.getReturnType(), "getIdFromBlock", "a", block.getReturnType());
            name = method(block.getReturnType(), "getLocalizedName", "f");
            if (id.getReturnType() != int.class || name.getReturnType() != String.class
                    || !hit.isAssignableFrom(view.trace.getReturnType())) throw new NoSuchMethodException();
        }

        private Object hitPos(Object hit) throws ReflectiveOperationException {
            if (hit == null || side.get(hit) == null) return null;
            Enum<?> kind = (Enum<?>) type.get(hit);
            return kind != null && "BLOCK".equals(kind.name()) ? position.invoke(hit) : null;
        }

        Object target(View view, Camera c, Object mc, Rows rows) throws ReflectiveOperationException {
            Object pos = hitPos(hover.get(mc));
            if (pos == null) return null;
            return mark(view, c, pos, false, rows) ? pos : null;
        }

        boolean mark(View view, Camera c, Object pos, boolean chest, Rows rows) throws ReflectiveOperationException {
            double size = chest ? 0.875 : 1;
            double dx = (Integer) x.invoke(pos) + 0.5 - c.x;
            double dy = (Integer) y.invoke(pos) + size / 2 - c.y;
            double dz = (Integer) z.invoke(pos) + 0.5 - c.z;
            double distance = Math.sqrt(dx * dx + dy * dy + dz * dz);
            if (distance > (chest ? 32 : 6) || !c.project(dx, dy, dz)) return false;
            Object end = chest ? view.vector.newInstance(c.x + dx, c.y + dy, c.z + dz)
                    : view.vector.newInstance(c.x - c.sy * c.cp * 6, c.y - c.sp * 6, c.z + c.cy * c.cp * 6);
            if (!pos.equals(hitPos(view.trace.invoke(c.world, c.origin, end)))) return false;
            // Only ask for the block at the confirmed, unobstructed hit.
            Object visible = block.invoke(state.invoke(c.world, pos));
            int blockId = (Integer) id.invoke(null, visible);
            if (blockId <= 0 || chest && blockId != 54) return false;
            String label = chest ? "Chest" : Entities.clean((String) name.invoke(visible), "Block");
            double halfW = c.scaleX * size / (2 * c.depth), halfH = c.scaleY * size / (2 * c.depth);
            double left = Math.max(0, c.screenX - halfW), right = Math.min(1, c.screenX + halfW);
            double top = Math.max(0, c.screenY - halfH), bottom = Math.min(1, c.screenY + halfH);
            rows.add(chest ? "chest" : "block", (left + right) / 2, (top + bottom) / 2,
                    right - left, bottom - top, label, distance);
            return true;
        }
    }

    /** Candidates come only from the renderer's current list of compiled tile entities. */
    private static final class Chests {
        final Field global, infos, chunk;
        final Method compiled, tiles, pos, world, invalid;

        Chests(Class<?> mc) throws ReflectiveOperationException {
            global = field(mc, null, "renderGlobal", "g");
            infos = field(global.getType(), List.class, "renderInfos", "m");
            chunk = field(element(infos.getGenericType()), null, "renderChunk", "a");
            compiled = method(chunk.getType(), "getCompiledChunk", "g");
            tiles = method(compiled.getReturnType(), "getTileEntities", "b");
            Class<?> tile = element(tiles.getGenericReturnType());
            pos = method(tile, "getPos", "v");
            world = method(tile, "getWorld", "z");
            invalid = method(tile, "isInvalid", "x");
        }

        private static Class<?> element(Type list) throws NoSuchFieldException {
            if (list instanceof ParameterizedType) {
                Type[] args = ((ParameterizedType) list).getActualTypeArguments();
                if (args.length == 1 && args[0] instanceof Class<?>) return (Class<?>) args[0];
            }
            throw new NoSuchFieldException("Missing renderer list type");
        }

        void emit(Blocks blocks, View view, Camera c, Object mc, Object target, Rows rows)
                throws ReflectiveOperationException {
            List<?> visible = (List<?>) infos.get(global.get(mc));
            int budget = 128, checked = 0;
            for (int i = 0, end = Math.min(128, visible.size()); i < end; i++) {
                Object data = compiled.invoke(chunk.get(visible.get(i)));
                if (data == null) continue;
                List<?> rendered = (List<?>) tiles.invoke(data);
                for (Object tile : rendered) {
                    if (--budget < 0 || checked >= 16 || rows.count >= 48) return;
                    if (tile == null) continue;
                    String name = tile.getClass().getSimpleName();
                    if (!("TileEntityChest".equals(name) || "aky".equals(name))) continue;
                    if ((Boolean) invalid.invoke(tile) || world.invoke(tile) != c.world) continue;
                    Object location = pos.invoke(tile);
                    if (location == null || location.equals(target)) continue;
                    checked++;
                    blocks.mark(view, c, location, true, rows);
                }
            }
        }
    }

    /** Airborne estimate only. Stop at the first block or occluded sample. */
    private static final class Trajectory {
        final Method held, item, id, using, duration;

        Trajectory(Class<?> player) throws ReflectiveOperationException {
            held = method(player, "getCurrentEquippedItem", "bZ");
            item = method(held.getReturnType(), "getItem", "b");
            id = method(item.getReturnType(), "getIdFromItem", "b", item.getReturnType());
            using = method(player, "getItemInUse", "bQ");
            duration = method(player, "getItemInUseDuration", "bT");
            if (id.getReturnType() != int.class || duration.getReturnType() != int.class) {
                throw new NoSuchMethodException();
            }
        }

        void emit(View view, Camera c, Object player, Rows rows) throws ReflectiveOperationException {
            Object stack = held.invoke(player);
            if (stack == null) return;
            int type = (Integer) id.invoke(null, item.invoke(stack));
            double speed = 1.5, gravity = 0.03;
            if (type == 261) {
                if (using.invoke(player) != stack) return;
                double charge = (Integer) duration.invoke(player) / 20.0;
                charge = Math.min(1, (charge * charge + 2 * charge) / 3);
                if (charge < 0.1) return;
                speed = 3 * charge;
                gravity = 0.05;
            } else if (type != 332 && type != 344 && type != 368) return;

            double x = -c.cy * 0.16, y = -0.1, z = -c.sy * 0.16;
            double vx = -c.sy * c.cp * speed, vy = -c.sp * speed, vz = c.cy * c.cp * speed;
            Object start = view.vector.newInstance(c.x + x, c.y + y, c.z + z);
            if (!view.clear(c, c.origin, start)) return;
            for (int i = 0; i < 18; i++) {
                x += vx;
                y += vy;
                z += vz;
                if (!c.project(x, y, z)) break;
                Object end = view.vector.newInstance(c.x + x, c.y + y, c.z + z);
                if (!view.clear(c, start, end) || !view.clear(c, c.origin, end)) break;
                rows.add("point", c.screenX, c.screenY, 0, 0, "0");
                start = end;
                vx *= 0.99;
                vy = vy * 0.99 - gravity;
                vz *= 0.99;
            }
        }
    }

    private static double mix(Field from, Field to, Object owner, double t) throws IllegalAccessException {
        double a = from.getDouble(owner);
        double b = to.getDouble(owner);
        return a + (b - a) * t;
    }

    private static Field field(Class<?> owner, Class<?> expected, String... names) throws NoSuchFieldException {
        for (String name : names) {
            for (Class<?> type = owner; type != null; type = type.getSuperclass()) {
                try {
                    Field f = type.getDeclaredField(name);
                    if (expected != null && !expected.isAssignableFrom(f.getType())) continue;
                    f.setAccessible(true);
                    return f;
                } catch (NoSuchFieldException missing) {
                    // Try the base class.
                }
            }
        }
        throw new NoSuchFieldException(names[0]);
    }

    private static Method method(Class<?> owner, String mcp, String obf, Class<?>... params) throws NoSuchMethodException {
        for (String name : new String[] {mcp, obf}) {
            for (Class<?> type = owner; type != null; type = type.getSuperclass()) {
                try {
                    Method m = type.getDeclaredMethod(name, params);
                    m.setAccessible(true);
                    return m;
                } catch (NoSuchMethodException missing) {
                    // Try the base class.
                }
            }
        }
        throw new NoSuchMethodException(mcp);
    }
}
