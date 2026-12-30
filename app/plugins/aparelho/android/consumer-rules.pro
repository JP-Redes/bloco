# O Rust acha este método pelo nome completo.
-keep class me.jpdev.bloco.aparelho.Nativo { *; }

# O WorkManager cria estas classes pelo nome. Sem os construtores, o app fecha ao abrir (banco)
# ou a verificação com o app fechado nunca roda (as outras).
-keep class * extends androidx.room.RoomDatabase { <init>(); }
-keep class * extends androidx.work.InputMerger { <init>(); }
-keep class * extends androidx.work.ListenableWorker {
    <init>(android.content.Context, androidx.work.WorkerParameters);
}
