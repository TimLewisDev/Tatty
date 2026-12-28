package dev.timlewis.tatty

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.content.pm.PackageInstaller.SessionParams
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.IntentCompat
import androidx.lifecycle.Lifecycle
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File
import java.util.concurrent.Executors

@InvokeArg
class InstallArgs {
  lateinit var path: String
}

// Hands a downloaded version of Tatty to Android. window.rs calls the commands, on the
// main thread.
@TauriPlugin
class InstallPlugin(activity: Activity) : Plugin(activity) {
  // Android can replace the activity while Tatty runs.
  private var screen = activity as AppCompatActivity

  // Android's question, until Tatty is on the screen again.
  private var question: Intent? = null

  // One after the other, so that an older update is never written beside a newer one.
  private val work = Executors.newSingleThreadExecutor()

  // Whether Tatty may install apps. If not, it opens the setting for it.
  @Command
  fun prepare(invoke: Invoke) {
    // Before Android 8, Android asks by itself when it gets the file.
    val allowed = Build.VERSION.SDK_INT < Build.VERSION_CODES.O ||
      screen.packageManager.canRequestPackageInstalls()
    if (!allowed) {
      val tatty = Uri.parse("package:${screen.packageName}")
      screen.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, tatty))
    }
    invoke.resolveObject(allowed)
  }

  // Answers only if the update didn't go through, because one that does ends this
  // process.
  @Command
  fun install(invoke: Invoke) {
    val file = File(invoke.parseArgs(InstallArgs::class.java).path)
    waiting?.invoke?.resolveObject("cancelled")
    question = null
    val update = Update(this, invoke)
    waiting = update
    work.execute {
      try {
        handOver(update, file)
      } catch (problem: Exception) {
        screen.runOnUiThread { update.fail(problem.message ?: problem.toString()) }
      }
    }
  }

  private fun handOver(update: Update, file: File) {
    val context = screen.applicationContext
    val installer = context.packageManager.packageInstaller
    for (older in installer.mySessions) {
      // One that is over by now can't be given up any more.
      runCatching { installer.abandonSession(older.sessionId) }
    }

    val params = SessionParams(SessionParams.MODE_FULL_INSTALL)
    params.setAppPackageName(context.packageName)
    params.setSize(file.length())
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      params.setRequireUserAction(SessionParams.USER_ACTION_NOT_REQUIRED)
    }
    val id = installer.createSession(params)
    update.session = id
    installer.openSession(id).use { session ->
      session.openWrite("Tatty.apk", 0, file.length()).use { out ->
        file.inputStream().use { it.copyTo(out) }
        session.fsync(out)
      }
      // Android adds the result to the intent, so it has to be mutable.
      val mutable =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
      val answer = PendingIntent.getBroadcast(
        context,
        0,
        Intent(context, InstallReceiver::class.java),
        PendingIntent.FLAG_UPDATE_CURRENT or mutable
      )
      session.commit(answer.intentSender)
    }
  }

  // Shows Android's question. An app in the background may not do that, so then it
  // waits until the person comes back.
  internal fun ask(question: Intent) {
    if (screen.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) {
      screen.startActivity(question)
    } else {
      this.question = question
    }
  }

  override fun onResume(activity: AppCompatActivity) {
    screen = activity
    val kept = question ?: return
    question = null
    try {
      activity.startActivity(kept)
    } catch (problem: Exception) {
      waiting?.fail(problem.message ?: problem.toString())
    }
  }

  // An update that waits for Android's answer.
  internal class Update(val plugin: InstallPlugin, val invoke: Invoke) {
    @Volatile
    var session = -1

    fun answer(how: String) {
      if (waiting === this) waiting = null
      invoke.resolveObject(how)
    }

    fun fail(reason: String) {
      if (waiting === this) waiting = null
      invoke.reject(reason)
    }
  }

  internal companion object {
    // The newest update of this run of Tatty. Only used on the main thread.
    var waiting: Update? = null
  }
}

// Gets Android's answers. It can also run in a new process without a window, because
// Android reports a finished update to the new version. Then nothing waits for it.
class InstallReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val update = InstallPlugin.waiting ?: return
    if (intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1) != update.session) return
    val reason = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
    when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, UNKNOWN)) {
      PackageInstaller.STATUS_PENDING_USER_ACTION -> {
        val question = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)
        try {
          update.plugin.ask(question!!)
        } catch (problem: Exception) {
          update.fail(problem.message ?: problem.toString())
        }
      }
      PackageInstaller.STATUS_SUCCESS -> {}
      PackageInstaller.STATUS_FAILURE_ABORTED -> update.answer(
        when {
          !intent.hasExtra(NOT_REGISTERED) -> "cancelled"
          intent.getIntExtra(NOT_REGISTERED, 0) == NO_CONNECTION -> "offline"
          else -> "blocked"
        }
      )
      else -> update.fail(reason ?: "it gave the number $status and no reason")
    }
  }

  private companion object {
    const val UNKNOWN = Int.MIN_VALUE

    // Why Google's check of the developer refused the update. Written out, because
    // older phones don't have the constants.
    const val NOT_REGISTERED = "android.content.pm.extra.DEVELOPER_VERIFICATION_FAILURE_REASON"
    const val NO_CONNECTION = 1
  }
}
