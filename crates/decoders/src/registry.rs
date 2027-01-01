//! The registry of decoders, keyed by descriptor id.
//!
//! Registering a descriptor is all a decoder needs to appear in the list, the configuration dialog,
//! the lane and the saved setup. Registration validates the descriptor and refuses an invalid one
//! (a developer error that is logged and never reaches the user as a crash).

use la_core::Error;

use crate::descriptor::Descriptor;
use crate::error;
use crate::generators::composite::Claim;
use crate::run::Run;
use crate::setup::Setup;

/// Creates the state of one pass of a decoder from a validated setup.
pub type Create = fn(&Setup) -> Result<Box<dyn Run>, Error>;

/// Makes the claim of a generator for a setup (`None` when the setup cannot be generated yet).
pub type MakeClaim = fn(&Setup) -> Option<Claim>;

/// Makes the claims of the generator of a decoder for all the setups of that decoder at once, for a
/// decoder whose instances can share channels and so must be generated together (the devices of one
/// SPI bus).
pub type MakeGroupClaims = fn(&[Setup]) -> Vec<Claim>;

/// Makes the claim of the generator of a decoder that reads other decoders: called for each setup of
/// the decoder with all the setups of the capture. The claim covers the channels of the instances the
/// setup reads, and takes the place of the claims of the generators of those instances.
pub type MakeStackedClaim = fn(&Setup, &[Setup]) -> Option<Claim>;

/// Makes the claim of a generator that drives only what no other takes (the inputs of Logic expressions):
/// called after every other generator, for each setup of the decoder, with the channels claimed so far.
pub type MakeLastClaim = fn(&Setup, u32) -> Option<Claim>;

/// The decoders the application knows.
#[derive(Debug, Default, Clone)]
pub struct Registry {
    entries: Vec<(&'static Descriptor, Option<Create>)>,
    generators: Vec<(&'static str, MakeClaim)>,
    group_generators: Vec<(&'static str, MakeGroupClaims)>,
    stacked_generators: Vec<(&'static str, MakeStackedClaim)>,
    last_generators: Vec<(&'static str, MakeLastClaim)>,
}

impl Registry {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The registry of the built-in decoders.
    #[must_use]
    pub fn builtin() -> Self {
        let mut registry = Self::new();
        // A built-in descriptor that fails validation is a bug caught by the tests.
        if let Err(e) = registry.register_decoder(
            &crate::decoders::clocked_bits::DESCRIPTOR,
            crate::decoders::clocked_bits::create,
        ) {
            tracing::error!(code = e.code(), "a built-in decoder was not registered");
        }
        if let Err(e) = registry.register_decoder(
            &crate::decoders::i2c::DESCRIPTOR,
            crate::decoders::i2c::create,
        ) {
            tracing::error!(code = e.code(), "a built-in decoder was not registered");
        }
        if let Err(e) = registry.register_decoder(
            &crate::decoders::spi::DESCRIPTOR,
            crate::decoders::spi::create,
        ) {
            tracing::error!(code = e.code(), "a built-in decoder was not registered");
        }
        if let Err(e) = registry.register_decoder(
            &crate::decoders::uart::DESCRIPTOR,
            crate::decoders::uart::create,
        ) {
            tracing::error!(code = e.code(), "a built-in decoder was not registered");
        }
        if let Err(e) = registry.register_decoder(
            &crate::decoders::modbus::DESCRIPTOR,
            crate::decoders::modbus::create,
        ) {
            tracing::error!(code = e.code(), "a built-in decoder was not registered");
        }
        if let Err(e) = registry.register_decoder(
            &crate::decoders::pcf8574::DESCRIPTOR,
            crate::decoders::pcf8574::create,
        ) {
            tracing::error!(code = e.code(), "a built-in decoder was not registered");
        }
        if let Err(e) = registry.register_decoder(
            &crate::decoders::parallel::DESCRIPTOR,
            crate::decoders::parallel::create,
        ) {
            tracing::error!(code = e.code(), "a built-in decoder was not registered");
        }
        if let Err(e) = registry.register_decoder(
            &crate::decoders::logic::DESCRIPTOR,
            crate::decoders::logic::create,
        ) {
            tracing::error!(code = e.code(), "a built-in decoder was not registered");
        }
        registry.generators.push((
            crate::decoders::clocked_bits::ID,
            crate::generators::clocked_bits::claim,
        ));
        registry
            .generators
            .push((crate::decoders::i2c::ID, crate::generators::i2c::claim));
        registry.generators.push((
            crate::decoders::parallel::ID,
            crate::generators::parallel::claim,
        ));
        registry
            .group_generators
            .push((crate::decoders::spi::ID, crate::generators::spi::claims));
        registry
            .group_generators
            .push((crate::decoders::uart::ID, crate::generators::uart::claims));
        registry.register_stacked_generator(
            crate::decoders::modbus::ID,
            crate::generators::modbus::claim,
        );
        // Before the expander's: a Parallel instance on its pins makes what it writes.
        registry.register_stacked_generator(
            crate::decoders::parallel::ID,
            crate::generators::parallel::stacked_claim,
        );
        registry.register_stacked_generator(
            crate::decoders::pcf8574::ID,
            crate::generators::pcf8574::claim,
        );
        // After every other generator: it drives only the inputs no other claim takes.
        registry
            .register_last_generator(crate::decoders::logic::ID, crate::generators::logic::claim);
        registry
    }

    /// Registers the generator of a decoder.
    pub fn register_generator(&mut self, id: &'static str, make: MakeClaim) {
        self.generators.push((id, make));
    }

    /// Registers the generator of a decoder that makes its claims for all the setups of the decoder at
    /// once (see [`MakeGroupClaims`]).
    pub fn register_group_generator(&mut self, id: &'static str, make: MakeGroupClaims) {
        self.group_generators.push((id, make));
    }

    /// Registers a generator that runs after every other one (see [`MakeLastClaim`]).
    pub fn register_last_generator(&mut self, id: &'static str, make: MakeLastClaim) {
        self.last_generators.push((id, make));
    }

    /// Registers the generator of a decoder that reads other decoders (see [`MakeStackedClaim`]).
    pub fn register_stacked_generator(&mut self, id: &'static str, make: MakeStackedClaim) {
        self.stacked_generators.push((id, make));
    }

    /// The claims of the generators of these setups (a setup whose decoder has no generator, or
    /// that is not complete, gives none). The setups of a decoder that makes its claims as a group
    /// are given to it together.
    #[must_use]
    pub fn claims(&self, setups: &[Setup]) -> Vec<Claim> {
        let mut claims: Vec<Claim> = setups
            .iter()
            .filter_map(|setup| {
                let (_, make) = self
                    .generators
                    .iter()
                    .find(|(id, _)| *id == setup.decoder)?;
                make(setup)
            })
            .collect();
        for (id, make) in &self.group_generators {
            let group: Vec<Setup> = setups
                .iter()
                .filter(|setup| setup.decoder == *id)
                .cloned()
                .collect();
            if !group.is_empty() {
                claims.extend(make(&group));
            }
        }
        // A generator above others makes the signal its lower instances read: their own claims give
        // way where they cover the same channels.
        let mut stacked: Vec<Claim> = Vec::new();
        for (id, make) in &self.stacked_generators {
            for setup in setups.iter().filter(|setup| setup.decoder == *id) {
                if let Some(claim) = make(setup, setups) {
                    if stacked.iter().all(|c| c.channels & claim.channels == 0) {
                        stacked.push(claim);
                    }
                }
            }
        }
        if !stacked.is_empty() {
            let covered = stacked.iter().fold(0, |mask, c| mask | c.channels);
            claims.retain(|c| c.channels & covered == 0);
            claims.extend(stacked);
        }
        let mut taken = claims.iter().fold(0, |mask, c| mask | c.channels);
        for (id, make) in &self.last_generators {
            for setup in setups.iter().filter(|setup| setup.decoder == *id) {
                if let Some(claim) = make(setup, taken) {
                    taken |= claim.channels;
                    claims.push(claim);
                }
            }
        }
        claims
    }

    /// Adds a decoder with the function that creates its passes.
    ///
    /// # Errors
    ///
    /// As [`Registry::register`].
    pub fn register_decoder(
        &mut self,
        descriptor: &'static Descriptor,
        create: Create,
    ) -> Result<(), Error> {
        self.register(descriptor)?;
        if let Some(entry) = self.entries.last_mut() {
            entry.1 = Some(create);
        }
        Ok(())
    }

    /// Creates the state of a pass for a validated setup.
    ///
    /// # Errors
    ///
    /// `decoder.invalid_setup` if the decoder is unknown or has no way to create passes; whatever
    /// the decoder reports otherwise.
    pub fn create(&self, setup: &Setup) -> Result<Box<dyn Run>, Error> {
        let create = self
            .entries
            .iter()
            .find(|(d, _)| d.id == setup.decoder)
            .and_then(|(_, create)| *create)
            .ok_or_else(|| error::invalid_setup("decoder: cannot be run"))?;
        create(setup)
    }

    /// Adds a decoder.
    ///
    /// # Errors
    ///
    /// The descriptor is invalid or its id is already registered; the registry is unchanged.
    pub fn register(&mut self, descriptor: &'static Descriptor) -> Result<(), Error> {
        if let Err(reason) = descriptor.validate() {
            tracing::error!(decoder = descriptor.id, %reason, "refused an invalid decoder descriptor");
            return Err(error::failed(format!(
                "invalid descriptor of `{}`: {reason}",
                descriptor.id
            )));
        }
        if self.get(descriptor.id).is_some() {
            return Err(error::failed(format!(
                "decoder `{}` is registered twice",
                descriptor.id
            )));
        }
        self.entries.push((descriptor, None));
        Ok(())
    }

    /// The decoder with this id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&'static Descriptor> {
        self.entries.iter().map(|(d, _)| *d).find(|d| d.id == id)
    }

    /// Every registered decoder, in registration order.
    #[must_use]
    pub fn list(&self) -> Vec<&'static Descriptor> {
        self.entries.iter().map(|(d, _)| *d).collect()
    }
}
