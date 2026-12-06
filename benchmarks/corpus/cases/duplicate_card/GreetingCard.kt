package sample.greeting

@Composable
fun GreetingCard(name: String) {
    Card {
        Text("Hola, $name")
    }
}
