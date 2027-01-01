package moo;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;

/** JNI entry points implemented by the bundled MooClient Rust runtime. */
public final class MooNative {
    private static final String RESOURCE = "/native/win64/moo_runtime.dll";
    private static final int MAX_DLL_BYTES = 64 * 1024 * 1024;

    static {
        loadBundledRuntime();
    }

    private MooNative() {}

    public static native long create();
    public static native void destroy(long context);
    public static native int publishHud(long context, byte[] frame);
    public static native int configure(long context, int mode, int fov, int range,
                                       int yawSpeed, int pitchSpeed, int reactionMs,
                                       int variationPercent);

    /**
     * player = [x, y, z, eyeHeight, yaw, pitch]. Each target has four doubles
     * [x, y, z, height]. targetFlags uses eligible=1, visible=2. On return,
     * output[0..1] holds yaw and pitch. Return 1 means camera deltas; 2 means
     * absolute angles for an immediate, visible camera turn.
     */
    public static native int aimTick(long context, long nowMs, int flags,
                                     double[] player, long[] ids, double[] targets,
                                     byte[] targetFlags, double[] output);

    /** Returns 1 for one ordinary player jump, 0 for no action, negative on error. */
    public static native int jumpTick(long context, long nowMs, int flags,
                                      int hurtTime, int delayMs, int maxWaitMs,
                                      int chancePct, int accuracyMinPct, int accuracyMaxPct);

    private static void loadBundledRuntime() {
        if (!System.getProperty("os.name", "").toLowerCase(java.util.Locale.ROOT).contains("windows")
                || !System.getProperty("os.arch", "").toLowerCase(java.util.Locale.ROOT).contains("64")) {
            throw new UnsatisfiedLinkError("MooClient requires 64-bit Windows for its native runtime");
        }
        byte[] binary;
        try (InputStream source = MooNative.class.getResourceAsStream(RESOURCE)) {
            if (source == null) {
                throw new UnsatisfiedLinkError("Bundled MooClient runtime is missing: " + RESOURCE);
            }
            ByteArrayOutputStream buffer = new ByteArrayOutputStream();
            byte[] chunk = new byte[8192];
            int read;
            while ((read = source.read(chunk)) != -1) {
                if (buffer.size() > MAX_DLL_BYTES - read) {
                    throw new IOException("MooClient runtime exceeds size limit");
                }
                buffer.write(chunk, 0, read);
            }
            binary = buffer.toByteArray();
        } catch (IOException error) {
            throw new UnsatisfiedLinkError("Cannot read MooClient runtime: " + error);
        }

        String hash = sha256(binary);
        String local = System.getenv("LOCALAPPDATA");
        Path base = local == null || local.isEmpty()
                ? Paths.get(System.getProperty("java.io.tmpdir")) : Paths.get(local);
        Path directory = base.resolve("MooClient").resolve("native");
        Path destination = directory.resolve("moo_runtime-" + hash + ".dll");
        try {
            Files.createDirectories(directory);
            if (!Files.exists(destination)) {
                Path part = Files.createTempFile(directory, "moo-runtime-", ".tmp");
                try {
                    Files.write(part, binary);
                    try {
                        Files.move(part, destination, StandardCopyOption.ATOMIC_MOVE);
                    } catch (AtomicMoveNotSupportedException unsupported) {
                        Files.move(part, destination);
                    } catch (java.nio.file.FileAlreadyExistsException concurrent) {
                        // Another game instance extracted the same content first.
                    }
                } finally {
                    Files.deleteIfExists(part);
                }
            }
            if (!hash.equals(sha256(Files.readAllBytes(destination)))) {
                throw new IOException("Extracted MooClient runtime failed integrity check");
            }
            System.load(destination.toAbsolutePath().toString());
        } catch (IOException error) {
            throw new UnsatisfiedLinkError("Cannot load MooClient runtime: " + error);
        }
    }

    static String sha256(byte[] bytes) {
        try {
            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            byte[] hash = digest.digest(bytes);
            StringBuilder text = new StringBuilder(hash.length * 2);
            for (byte value : hash) {
                int unsigned = value & 0xff;
                text.append(Character.forDigit(unsigned >>> 4, 16));
                text.append(Character.forDigit(unsigned & 0x0f, 16));
            }
            return text.toString();
        } catch (NoSuchAlgorithmException impossible) {
            throw new AssertionError(impossible);
        }
    }
}
