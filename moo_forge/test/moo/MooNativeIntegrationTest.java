package moo;

/** Runs from the finished JAR to verify its embedded DLL and JNI symbols. */
public final class MooNativeIntegrationTest {
    private MooNativeIntegrationTest() {}

    public static void main(String[] args) {
        long context = MooNative.create();
        check(context > 0, "Native context creation");
        try {
            check(MooNative.configure(context, 0, 90, 60, 30, 20, 0, 0) == 0,
                    "Configure Normal mode");
            double[] player = {0, 0, 0, 1.62, 0, 0};
            long[] ids = {42};
            double[] targets = {1, 0, 3, 1.8};
            byte[] targetFlags = {3};
            double[] output = new double[2];
            int kind = MooNative.aimTick(context, 10, 0b1011, player,
                    ids, targets, targetFlags, output);
            check(kind == 1, "Aim should return camera movement, got " + kind);
            check(Double.isFinite(output[0]) && Double.isFinite(output[1]),
                    "Aim output should be finite");
            check(Math.abs(output[0]) + Math.abs(output[1]) > 0.01,
                    "Normal should move the camera toward an off-center target");
            check(MooNative.aimTick(context, 20, 0, player, ids,
                    targets, targetFlags, output) == 0, "Disabled Aim should reset");
            check(MooNative.aimTick(context, 30, 0b1011, player,
                    ids, new double[0], targetFlags, output) == -2,
                    "Mismatched target arrays should be rejected");
            check(MooNative.configure(context, 2, 90, 60, 25, 18, 50, 0) == 0,
                    "Configure Human mode");
            check(MooNative.aimTick(context, 40, 0b1011, player,
                    ids, targets, targetFlags, output) == 0,
                    "Human should wait for its reaction delay");
            check(MooNative.aimTick(context, 90, 0b1011, player,
                    ids, targets, targetFlags, output) == 1,
                    "Human should move after its reaction delay");

            int activeJump = 0b1111;
            check(MooNative.jumpTick(context, 100, activeJump, 0, 40, 100) == 0,
                    "Jump baseline");
            check(MooNative.jumpTick(context, 110, activeJump, 10, 40, 100) == 0,
                    "Jump should wait after damage");
            check(MooNative.jumpTick(context, 150, activeJump, 10, 40, 100) == 1,
                    "Jump should fire after delay on ground");
            check(MooNative.jumpTick(context, 151, activeJump, 10, 40, 100) == 0,
                    "Jump should fire only once");
            check(MooNative.jumpTick(context, 160, activeJump | (1 << 4), 10, 40, 100) == 0,
                    "Open menu should cancel JumpReset");
        } finally {
            MooNative.destroy(context);
        }
        check(MooNative.jumpTick(context, 200, 0, 0, 0, 180) == -1,
                "Destroyed handle should be rejected");
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
