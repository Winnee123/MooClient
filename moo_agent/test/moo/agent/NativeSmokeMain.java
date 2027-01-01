package moo.agent;

import moo.MooNative;

/** Checks the JNI signatures against the bundled DLL in a plain JVM. */
public final class NativeSmokeMain {
    private NativeSmokeMain() {
    }

    public static void main(String[] args) {
        if (GameBridge.shortestTurn(-358.0) != 2.0 || GameBridge.shortestTurn(358.0) != -2.0
                || GameBridge.shortestTurn(719.0) != -1.0 || GameBridge.shortestTurn(-1081.0) != -1.0) {
            throw new AssertionError("Visible turn took the long way around");
        }
        long context = MooNative.create();
        if (context <= 0) {
            throw new AssertionError("Native context creation failed");
        }
        try {
            byte[] hud = (System.currentTimeMillis() + "\nping,0,0,0,0,123\n")
                    .getBytes(java.nio.charset.StandardCharsets.US_ASCII);
            if (MooNative.publishHud(context, hud) != 0 || MooNative.publishHud(context, new byte[16384]) != 0
                    || MooNative.publishHud(context, new byte[16385]) >= 0
                    || MooNative.publishHud(0L, hud) >= 0 || MooNative.publishHud(context, new byte[0]) != 0) {
                throw new AssertionError("HUD publication or frame validation failed");
            }
            int configured = MooNative.configure(context, 0, 90, 60, 30, 30, 0, 0);
            if (configured != 0) {
                throw new AssertionError("Native configuration failed: " + configured);
            }
            double[] output = new double[2];
            int aim = MooNative.aimTick(context, 1L, 0,
                    new double[] {0, 0, 0, 1.62, 0, 0},
                    new long[0], new double[0], new byte[0], output);
            if (aim != 0) {
                throw new AssertionError("Empty aim tick failed: " + aim);
            }
            int activeAim = MooNative.aimTick(context, 2L, 1 | 2 | 8,
                    new double[] {0, 0, 0, 1.62, 0, 0},
                    new long[] {42}, new double[] {1, 0, 3, 1.8},
                    new byte[] {3}, output);
            if (activeAim != 1 || !Double.isFinite(output[0])
                    || !Double.isFinite(output[1])
                    || Math.abs(output[0]) < 0.0001) {
                throw new AssertionError("Enabled aim tick did not return a camera delta");
            }

            int jumpFlags = 1 | 2 | 4 | 8;
            int beforeDamage = MooNative.jumpTick(context, 10L, jumpFlags, 0, 0, 180, 100, 100, 100);
            int onDamage = MooNative.jumpTick(context, 20L, jumpFlags, 10, 0, 180, 100, 100, 100);
            int afterDamage = MooNative.jumpTick(context, 30L, jumpFlags, 9, 0, 180, 100, 100, 100);
            if (beforeDamage != 0 || onDamage != 1 || afterDamage != 0) {
                throw new AssertionError("Jump Reset did not fire exactly once on damage");
            }
            if (MooNative.jumpTick(context, 40L, jumpFlags, 10, 0, 180, 0, 100, 100) != 0
                    || MooNative.jumpTick(context, 50L, jumpFlags, 9, 0, 180, 100, 100, 100) != 0) {
                throw new AssertionError("Chance 0 must skip the entire damage pulse");
            }
            if (MooNative.jumpTick(context, 60L, jumpFlags, 10, 0, 180, 100, 0, 0) != 0
                    || MooNative.jumpTick(context, 109L, jumpFlags, 10, 0, 180, 100, 0, 0) != 0
                    || MooNative.jumpTick(context, 110L, jumpFlags, 9, 0, 180, 100, 0, 0) != 1) {
                throw new AssertionError("Accuracy 0 must add one tick");
            }
        } finally {
            MooNative.destroy(context);
        }
        System.out.println("JNI signatures passed");
    }
}
