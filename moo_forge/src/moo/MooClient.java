package moo;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.entity.EntityPlayerSP;
import net.minecraft.entity.player.EntityPlayer;
import net.minecraft.util.MovingObjectPosition;
import net.minecraftforge.common.MinecraftForge;
import net.minecraftforge.fml.common.FMLCommonHandler;
import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.common.event.FMLInitializationEvent;
import net.minecraftforge.fml.common.eventhandler.SubscribeEvent;
import net.minecraftforge.fml.common.gameevent.TickEvent;
import org.lwjgl.opengl.Display;

/** Game-thread bridge for the independent MooClient native engines. */
@Mod(modid = "moo_client", name = "MooClient", version = "1.0.0",
        clientSideOnly = true, acceptedMinecraftVersions = "[1.8.9]",
        acceptableRemoteVersions = "*")
public final class MooClient {
    private static final long START_NANOS = System.nanoTime();
    private static final double[] EMPTY_PLAYER = new double[6];
    private static final long[] EMPTY_IDS = new long[0];
    private static final double[] EMPTY_TARGETS = new double[0];
    private static final byte[] EMPTY_FLAGS = new byte[0];
    private final MooSettings.Watcher settings = MooSettings.Watcher.local();
    private final MooHudHeartbeat hudMenu = MooHudHeartbeat.local();
    private final double[] output = new double[2];
    private long context;
    private MooSettings configuredAim;
    private boolean failed;

    @Mod.EventHandler
    public void init(FMLInitializationEvent ignored) {
        try {
            context = MooNative.create();
            if (context == 0) throw new IllegalStateException("Native context allocation failed");
        } catch (LinkageError | RuntimeException error) {
            fail("Cannot start native runtime", error);
            return;
        }
        MinecraftForge.EVENT_BUS.register(this);
        if (FMLCommonHandler.instance().bus() != MinecraftForge.EVENT_BUS) {
            FMLCommonHandler.instance().bus().register(this);
        }
    }

    @SubscribeEvent
    public void onClientTick(TickEvent.ClientTickEvent event) {
        if (event.phase != TickEvent.Phase.END || failed || context == 0) return;
        long nowMs = (System.nanoTime() - START_NANOS) / 1_000_000L;
        MooSettings config = settings.refresh(nowMs);
        if (!config.sameAimConfiguration(configuredAim)) {
            int[] aim = config.aim;
            int result = MooNative.configure(context, config.aimMode,
                    aim[0], aim[1], aim[2], aim[3], aim[4], aim[5]);
            if (result < 0) {
                fail("Cannot configure native Aim Assist: " + result, null);
                return;
            }
            configuredAim = config;
        }

        Minecraft mc = Minecraft.getMinecraft();
        EntityPlayerSP player = mc.thePlayer;
        if (player == null || mc.theWorld == null || mc.playerController == null) {
            resetOnMissingWorld(nowMs, config);
            return;
        }

        boolean focused = Display.isActive() && mc.inGameHasFocus;
        boolean menuOpen = mc.currentScreen != null || mc.isGamePaused() || hudMenu.isMenuOpen();
        boolean alive = player.isEntityAlive() && !player.isSpectator();
        boolean attacking = mc.gameSettings.keyBindAttack.isKeyDown();
        boolean mining = attacking && mc.objectMouseOver != null
                && mc.objectMouseOver.typeOfHit == MovingObjectPosition.MovingObjectType.BLOCK;
        int aimFlags = aimFlags(config.aimEnabled && alive, focused, menuOpen,
                attacking, player.isUsingItem(), mining);
        double[] playerData = new double[]{player.posX, player.posY, player.posZ,
                player.getEyeHeight(), player.rotationYaw, player.rotationPitch};
        Targets targets = (aimFlags & 1) != 0 && focused && !menuOpen && attacking && !mining
                ? collectPlayers(mc, player)
                : Targets.EMPTY;

        int aimResult = MooNative.aimTick(context, nowMs, aimFlags, playerData,
                targets.ids, targets.positions, targets.flags, output);
        if (aimResult < 0) {
            fail("Native Aim Assist tick failed: " + aimResult, null);
            return;
        }
        if (aimResult == 1 && Double.isFinite(output[0]) && Double.isFinite(output[1])) {
            player.rotationYaw += (float) output[0];
            player.rotationPitch = (float) Math.max(-90.0,
                    Math.min(90.0, player.rotationPitch + output[1]));
        }
        // Result 2 is a server rotation. This adapter has no packet hook and
        // never applies it to the camera or claims Silent is available.

        int jumpFlags = jumpFlags(config.jumpEnabled, player.onGround, alive,
                focused, menuOpen, player.isInWater(), player.isInLava(),
                player.isRiding(), player.capabilities.isFlying);
        int jumpResult = MooNative.jumpTick(context, nowMs, jumpFlags,
                player.hurtTime, config.jumpDelayMs, config.jumpMaxWaitMs);
        if (jumpResult < 0) {
            fail("Native JumpReset tick failed: " + jumpResult, null);
            return;
        }
        if (jumpResult == 1) player.jump();
    }

    private void resetOnMissingWorld(long nowMs, MooSettings config) {
        int aimResult = MooNative.aimTick(context, nowMs, 0, EMPTY_PLAYER,
                EMPTY_IDS, EMPTY_TARGETS, EMPTY_FLAGS, output);
        int jumpResult = MooNative.jumpTick(context, nowMs, 0, 0,
                config.jumpDelayMs, config.jumpMaxWaitMs);
        if (aimResult < 0 || jumpResult < 0) {
            fail("Cannot reset native engines without a world", null);
        }
    }

    static int aimFlags(boolean enabled, boolean focused, boolean menuOpen,
                        boolean attacking, boolean usingItem, boolean mining) {
        return bit(enabled, 0) | bit(focused, 1) | bit(menuOpen, 2)
                | bit(attacking, 3) | bit(usingItem, 4) | bit(mining, 5);
    }

    static int jumpFlags(boolean enabled, boolean onGround, boolean alive,
                         boolean focused, boolean menuOpen, boolean water,
                         boolean lava, boolean riding, boolean flying) {
        return bit(enabled, 0) | bit(onGround, 1) | bit(alive, 2)
                | bit(focused, 3) | bit(menuOpen, 4) | bit(water, 5)
                | bit(lava, 6) | bit(riding, 7) | bit(flying, 8);
    }

    private static int bit(boolean value, int offset) {
        return value ? 1 << offset : 0;
    }

    private static Targets collectPlayers(Minecraft mc, EntityPlayerSP local) {
        List<EntityPlayer> candidates = new ArrayList<>();
        for (EntityPlayer other : mc.theWorld.playerEntities) {
            if (other == local || !other.isEntityAlive() || other.isSpectator()
                    || other.isInvisibleToPlayer(local) || local.isOnSameTeam(other)
                    || !local.canEntityBeSeen(other)) continue;
            candidates.add(other);
            if (candidates.size() == 4096) break;
        }
        int count = candidates.size();
        long[] ids = new long[count];
        double[] positions = new double[count * 4];
        byte[] flags = new byte[count];
        for (int index = 0; index < count; index++) {
            EntityPlayer other = candidates.get(index);
            ids[index] = other.getUniqueID().getMostSignificantBits()
                    ^ other.getUniqueID().getLeastSignificantBits();
            positions[index * 4] = other.posX;
            positions[index * 4 + 1] = other.posY;
            positions[index * 4 + 2] = other.posZ;
            positions[index * 4 + 3] = other.height;
            flags[index] = 3;
        }
        return new Targets(ids, positions, flags);
    }

    private void fail(String message, Throwable error) {
        if (failed) return;
        failed = true;
        System.err.println("[MooClient] " + message);
        if (error != null) error.printStackTrace(System.err);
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
