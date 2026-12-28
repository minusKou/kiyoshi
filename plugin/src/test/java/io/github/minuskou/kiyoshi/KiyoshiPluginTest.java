package io.github.minuskou.kiyoshi;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.UUID;
import org.junit.jupiter.api.Test;

class KiyoshiPluginTest {
    @Test
    void onlyFloodgatePlayersCanUseADot() {
        UUID floodgate = new UUID(0, 2535412345678901L);
        UUID offline = UUID.nameUUIDFromBytes("OfflinePlayer:.Cool_Guy".getBytes());

        assertFalse(KiyoshiPlugin.isFakeBedrock(".Cool_Guy", floodgate));
        assertTrue(KiyoshiPlugin.isFakeBedrock(".Cool_Guy", offline));
        assertFalse(KiyoshiPlugin.isFakeBedrock("Alice", offline));
    }
}
