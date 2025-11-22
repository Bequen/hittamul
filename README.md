# Hittamul

Generates XML files from template XML file and fetches data from JSON.

The generator allows handling any element with a function, that can work with it's DOM subtree any way it likes. You can for example implement `map` feature, that takes JSON array property from the data and maps each element. For example take array of shop items and map each to HTML code to display it on your website:

```html

<!-- You can use namespaces to not screw up with any framework -->
<html xmlns:y="hittamul.controls"
      xmlns:y="my.components">
<!-- ... -->
<body>
<!-- ... -->
    <y:def ns="my.components" name="hello">
        <p>Hello {{$.who}}</p>
    </y:def>

    <y:map source="$.shop.items[*]" as="item">
        <div class="shop-item">
            <h3>{{$.item.name}}</h3>
            <p>{{$.item.desc}}</p>

            <x:hello who="{{$.item.name}}"/>
        </div>
    </y:map>
<!-- ... -->
</body>
</html>

```

And with the right JSON, the output will look like:

```html

<!-- You can use namespaces to not screw up with any framework -->
<html xmlns:y="hittamul.controls">
<!-- ... -->
<body>
<!-- ... -->
    <div class="shop-item">
        <h3>Item 1</h3>
        <p>Small item.</p>

        <p>Hello Item 1</p>
    </div>

    <div class="shop-item">
        <h3>Item 2</h3>
        <p>Large item.</p>

        <p>Hello Item 2</p>
    </div>

    <div class="shop-item">
        <h3>Item 3</h3>
        <p>Medium item.</p>

        <p>Hello Item 3</p>
    </div>
<!-- ... -->
</body>
</html>

```

## Usage

1. Download the source code
2. `cargo install --path .`
3. `$ hittamul --template input-file.html --data data-file.json --output output-file.html`
4. Serve the `output-file.html` any way you like

