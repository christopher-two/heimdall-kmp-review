package sample.welcome

@Composable
fun WelcomeCard(name: String) {
    Card {
        Text("Hola, $name")
    }
}
