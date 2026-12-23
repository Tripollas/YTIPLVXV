package com.funfun.app.data

import android.content.Context
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

private val Context.dataStore by preferencesDataStore(name = "funfun_settings")

/** Datos NO sensibles de la identidad activa y preferencias de la app. */
data class AppSettings(
    val userId: String,
    val displayName: String,
    val isCustomName: Boolean,
    val hapticsEnabled: Boolean,
)

/** DataStore: preferencias sin información sensible (los secretos van en SecurePrefs). */
class SettingsStore(private val context: Context) {

    val settings: Flow<AppSettings> = context.dataStore.data.map { prefs ->
        AppSettings(
            userId = prefs[KEY_USER_ID] ?: "",
            displayName = prefs[KEY_DISPLAY_NAME] ?: "",
            isCustomName = prefs[KEY_IS_CUSTOM] ?: false,
            hapticsEnabled = prefs[KEY_HAPTICS] ?: true,
        )
    }

    suspend fun saveIdentity(userId: String, displayName: String, isCustomName: Boolean) {
        context.dataStore.edit { prefs ->
            prefs[KEY_USER_ID] = userId
            prefs[KEY_DISPLAY_NAME] = displayName
            prefs[KEY_IS_CUSTOM] = isCustomName
        }
    }

    suspend fun setHaptics(enabled: Boolean) {
        context.dataStore.edit { it[KEY_HAPTICS] = enabled }
    }

    suspend fun clearIdentity() {
        context.dataStore.edit { prefs ->
            prefs.remove(KEY_USER_ID)
            prefs.remove(KEY_DISPLAY_NAME)
            prefs.remove(KEY_IS_CUSTOM)
        }
    }

    private companion object {
        val KEY_USER_ID = stringPreferencesKey("user_id")
        val KEY_DISPLAY_NAME = stringPreferencesKey("display_name")
        val KEY_IS_CUSTOM = booleanPreferencesKey("is_custom_name")
        val KEY_HAPTICS = booleanPreferencesKey("haptics_enabled")
    }
}
