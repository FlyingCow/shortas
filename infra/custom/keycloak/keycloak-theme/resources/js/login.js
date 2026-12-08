// Runs on every page of the Shortas login theme: our own login.ftl and the
// Keycloak base pages (register, reset/update password, OTP, ...) rendered
// through template.ftl. Keep it generic: no page-specific ids.
document.addEventListener('DOMContentLoaded', function () {
  var card = document.querySelector('.shortas-login-card') || document;
  var forms = card.querySelectorAll('form');

  var TEXT_TYPES = ['text', 'email', 'password', 'tel', 'number', 'search', 'url', ''];

  function isFocusable(input) {
    if (input.disabled || input.readOnly) return false;
    if (input.tagName === 'INPUT' && TEXT_TYPES.indexOf((input.getAttribute('type') || '').toLowerCase()) === -1) {
      return false;
    }
    // Visible: rendered with a box (hidden inputs, display:none ancestors fail this).
    return input.offsetParent !== null || input.getClientRects().length > 0;
  }

  // Focus the first visible, enabled, empty text field in document order.
  // If everything is filled in, leave focus alone.
  var fields = [];
  forms.forEach(function (form) {
    form.querySelectorAll('input, textarea').forEach(function (input) {
      if (isFocusable(input)) fields.push(input);
    });
  });
  for (var i = 0; i < fields.length; i++) {
    if (!fields[i].value) {
      fields[i].focus();
      break;
    }
  }

  // Busy state on submit, for every form. Disabling the button right away
  // would drop its name/value from the submitted data (Keycloak reads e.g.
  // name="login" or name="cancel-aia"), so defer it past the submit.
  forms.forEach(function (form) {
    form.addEventListener('submit', function (event) {
      if (form.dataset.submitting) {
        event.preventDefault();
        return;
      }
      form.dataset.submitting = 'true';
      var btn = event.submitter || form.querySelector('[type="submit"]');
      if (!btn) return;
      setTimeout(function () {
        btn.disabled = true;
        btn.classList.add('shortas-btn-loading');
        if (btn.tagName === 'BUTTON') {
          var label = btn.textContent.trim();
          btn.innerHTML = '<span class="shortas-btn-spinner"></span> ' + label;
        }
      }, 0);
    });
  });

  // Inline validation: mark empty required fields on blur.
  var required = card.querySelectorAll(
    'input[required], input[aria-required="true"], textarea[required], textarea[aria-required="true"], .shortas-form-input'
  );
  required.forEach(function (input) {
    input.addEventListener('blur', function () {
      if (this.value.trim() === '') {
        this.classList.add('is-invalid');
      } else {
        this.classList.remove('is-invalid');
      }
    });

    input.addEventListener('input', function () {
      this.classList.remove('is-invalid');
    });
  });
});
