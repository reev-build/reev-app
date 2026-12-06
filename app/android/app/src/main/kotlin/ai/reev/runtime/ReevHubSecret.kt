// Live code: the hub's cipher secret, AES-256-GCM wrapped by a non-exportable Android Keystore key.
// Called from ReevRuntimeService.kt just before ReevNative.start(); the unwrapped secret rides in the
// start config as `hubSecret`, and Rust skips its own <files>/.zcode/hub-secret read
// (backend/crates/reev-android/src/lib.rs, StartConfig::hub_secret).
// Why wrap a data key instead of handing the Keystore key to Rust: the Keystore key never leaves the
// TEE, and the cipher in Rust (backend/crates/reev-services/src/cipher.rs, AES-256-GCM over
// sha256(secret)) stays exactly as it is. What changes is only where the 64-char secret string lives.
//   On disk: <files>/.zcode/hub-secret.enc, mode 0600, text `ks:v1:` + base64(iv || ciphertext).
//   No AAD. IV: 12 random bytes per wrap; setRandomizedEncryptionRequired(true) makes the Keystore
//   refuse a repeated IV rather than produce one.
// No user-auth requirement: the hub boots from a foreground service and from a cold start with the
// screen off (scheduled automations), so a biometric prompt would strand the boot.
// Backup: this patch adds NO exclude, deliberately. android:allowBackup="false" (AndroidManifest.xml:19)
// plus res/xml/reev_backup_rules.xml and res/xml/reev_data_extraction_rules.xml already exclude root,
// file, database, sharedpref and external wholesale, in the cloud-backup block and in the
// device-transfer block, so hub-secret.enc and credentials.json are covered by the wildcard and a named
// entry would sit inside its own superset. If anyone ever narrows those rules, hub-secret.enc has to be
// named there: a restored blob on a device that does not hold the key is the one way a user reaches the
// key-loss message for a reason they cannot connect to anything they did.
// Migration: the plaintext secret a pre-wrap build wrote (<files>/.zcode/hub-secret) is wrapped on the
// first boot after the update and then deleted. If the wrap cannot be undone but that file is still on
// disk, the secret is re-wrapped from it rather than replaced, so the user's stored credentials survive.
package ai.reev.runtime

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.util.Log
import java.io.File
import java.io.IOException
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

object ReevHubSecret {
    private const val TAG = "ReevHubSecret"
    private const val ALIAS = "reev.hub-secret.v1"
    private const val KEYSTORE = "AndroidKeyStore"
    private const val PREFIX = "ks:v1:"
    private const val IV_LEN = 12
    private const val TAG_BITS = 128
    private const val PLAIN = "hub-secret"
    private const val WRAPPED = "hub-secret.enc"
    private const val SECRET_HEX_LEN = 64

    /**
     * [value]: the 64-char hex secret Rust hashes into its cipher key.
     * [keyLoss]: null when the secret is the user's own (first run, migration, or a successful unwrap);
     * set to the reason when the previous secret could not be recovered and a new one had to be issued.
     * A non-null value means stored credentials will ask the user to sign in again; the message the
     * user sees for that is a separate, later unit.
     */
    data class Secret(val value: String, val keyLoss: String?)

    /** Unwrap, migrate, or mint the hub secret. Throws only when the Keystore itself is unusable. */
    fun getOrCreate(dir: File): Secret {
        dir.mkdirs()
        val enc = File(dir, WRAPPED)
        val plain = File(dir, PLAIN)

        if (enc.isFile) {
            try {
                val v = unwrapFile(enc)
                // A plaintext copy left by a build before this patch (or by an interrupted migration)
                // is the thing this patch removes. It is also how the previous secret survives a key
                // loss, so it is only deleted once the wrap has been read back successfully.
                if (plain.isFile && plain.delete()) Log.i(TAG, "removed the plaintext hub secret; the wrap is in place")
                return Secret(v, null)
            } catch (t: Throwable) {
                val salvage = readPlain(plain)
                if (salvage != null) {
                    Log.w(TAG, "hub-secret.enc did not unwrap (" + why(t) + "); re-wrapping the plaintext secret on disk")
                    // The damaged entry would fail the same way on every later boot.
                    deleteKey()
                    writeWrapped(enc, salvage)
                    if (!plain.delete()) Log.w(TAG, "could not delete the plaintext hub secret; it is still on disk")
                    return Secret(salvage, null)
                }
                Log.e(TAG, "hub-secret.enc did not unwrap (" + why(t) + ") and no plaintext secret remains; issuing a new one", t)
                val fresh = newSecret()
                deleteKey()
                writeWrapped(enc, fresh)
                return Secret(fresh, why(t))
            }
        }

        // First boot after the update: the plaintext file a pre-wrap build wrote.
        val migrated = readPlain(plain)
        if (migrated != null) {
            writeWrapped(enc, migrated)
            if (!plain.delete()) Log.w(TAG, "could not delete the plaintext hub secret; it is still on disk")
            Log.i(TAG, "hub secret migrated into the Keystore wrap")
            return Secret(migrated, null)
        }

        val fresh = newSecret()
        writeWrapped(enc, fresh)
        return Secret(fresh, null)
    }

    /** Wrap [plain] into [enc] atomically, then read it back: the plaintext is only unlinked by the caller
     *  once this returned, so a wrap that cannot be undone never strands the data it protects. */
    private fun writeWrapped(enc: File, plain: String) {
        val body = PREFIX + Base64.encodeToString(wrap(plain), Base64.NO_WRAP)
        val tmp = File(enc.parentFile, enc.name + ".tmp")
        tmp.writeText(body)
        restrict(tmp)
        // rename(2) replaces an existing target on the same filesystem: no reader sees a half-written blob.
        if (!tmp.renameTo(enc)) {
            tmp.delete()
            throw IOException("could not place " + enc.name)
        }
        restrict(enc)
        val back = unwrapFile(enc)
        check(back == plain) { "hub-secret.enc read back as a different value" }
    }

    private fun wrap(plain: String): ByteArray {
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, key() ?: createKey())
        return c.iv + c.doFinal(plain.toByteArray(Charsets.UTF_8))
    }

    private fun unwrapFile(f: File): String {
        val s = f.readText().trim()
        require(s.startsWith(PREFIX)) { "hub-secret.enc is not a ks:v1 blob" }
        val blob = Base64.decode(s.substring(PREFIX.length), Base64.NO_WRAP)
        require(blob.size > IV_LEN + TAG_BITS / 8) { "wrapped secret is " + blob.size + " bytes, too short to hold an IV and a tag" }
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(
            Cipher.DECRYPT_MODE,
            key() ?: throw IllegalStateException("Keystore key " + ALIAS + " is gone"),
            GCMParameterSpec(TAG_BITS, blob.copyOfRange(0, IV_LEN))
        )
        return String(c.doFinal(blob.copyOfRange(IV_LEN, blob.size)), Charsets.UTF_8)
    }

    private fun keyStore(): KeyStore = KeyStore.getInstance(KEYSTORE).apply { load(null) }

    private fun key(): SecretKey? = keyStore().getKey(ALIAS, null) as? SecretKey

    private fun createKey(): SecretKey {
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        gen.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .setRandomizedEncryptionRequired(true)
                .setUserAuthenticationRequired(false)
                .build()
        )
        return gen.generateKey()
    }

    private fun deleteKey() {
        try {
            keyStore().deleteEntry(ALIAS)
        } catch (t: Throwable) {
            Log.w(TAG, "could not delete Keystore key " + ALIAS + ": " + why(t))
        }
    }

    /** The plaintext secret of a pre-wrap build, if it is still there and looks like one. */
    private fun readPlain(f: File): String? = try {
        if (!f.isFile) null else f.readText().trim().takeIf { it.length >= SECRET_HEX_LEN }
    } catch (t: Throwable) {
        Log.w(TAG, "hub-secret unreadable: " + why(t))
        null
    }

    private fun newSecret(): String {
        val b = ByteArray(32)
        SecureRandom().nextBytes(b)
        val sb = StringBuilder(SECRET_HEX_LEN)
        for (x in b) sb.append("%02x".format(x.toInt() and 0xff))
        return sb.toString()
    }

    /** Owner-only, matching the 0600 the Rust file path sets. The parent directory is already app-private. */
    private fun restrict(f: File) {
        f.setReadable(false, false)
        f.setReadable(true, true)
        f.setWritable(false, false)
        f.setWritable(true, true)
    }

    private fun why(t: Throwable): String = t.javaClass.simpleName + (t.message?.let { ": " + it } ?: "")
}
