# Règles R8/ProGuard transmises aux applications qui embarquent le SDK VORQALUX (AAR).
# Les fonctions natives sont liées par leur NOM (symboles Java_com_vorqalux_sdk_internal_*
# exportés par libvorqalux_rx.so et libvorqalux_tx.so, sans RegisterNatives) : ni les classes
# internes qui les déclarent ni leurs méthodes natives ne doivent être renommées ou retirées.
-keep class com.vorqalux.sdk.internal.RxNative {
    native <methods>;
}
-keep class com.vorqalux.sdk.internal.TxNative {
    native <methods>;
}
# Les codes d'erreur se lisent par VorqaluxException.code ; rien d'autre n'est appelé par réflexion.
