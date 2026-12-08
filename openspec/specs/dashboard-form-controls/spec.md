# dashboard-form-controls Specification

## Purpose

Defines one size and look for single-line text inputs, textareas and dropdown triggers across dashboard pages, so forms feel like parts of one product.

## Requirements

### Requirement: Text controls share one standard size
Every default-size single-line text input on a dashboard page or in a dashboard dialog SHALL have the same rendered height, font size, horizontal padding, border width and corner radius as every other one, including those in the conversion and route create/edit forms. Inputs marked as the small variant are exempt.

#### Scenario: Conversion editor matches route form
- **WHEN** the conversion create form and the route create form are shown at the same viewport width
- **THEN** the conversion Name input and the route destination URL input have the same height, font size, padding and corner radius

#### Scenario: Conversion step inputs
- **WHEN** a user adds a funnel step in the conversion editor
- **THEN** the step's Name, key and Default value inputs have the same height as the conversion's Name input

### Requirement: Dropdowns match text input height
In a dashboard form, a full-width dropdown trigger SHALL have the same rendered height as a default-size text input, so controls side by side in a form grid line up.

#### Scenario: Basics grid in the conversion editor
- **WHEN** the conversion editor's Basics section shows the Name input next to the Short domain dropdown
- **THEN** both controls have the same height, and their top and bottom edges line up

### Requirement: Textareas match text input styling
A multi-line textarea on a dashboard page SHALL use the same font size, horizontal padding, border and corner radius as a default-size text input.

#### Scenario: Allowed origins field
- **WHEN** the conversion editor shows the allowed origins textarea
- **THEN** its text size, padding, border and corner radius match the conversion Name input
